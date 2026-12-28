use std::{mem, pin::pin, sync::Arc, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use parking_lot::Mutex;
use tiller_client::{CloudflareError, CloudflarePass, Entrance, Errand, Post};
use tiller_protocol::Secret;
use tokio::{
    runtime::Builder,
    select,
    sync::{Notify, mpsc, oneshot, watch},
    time::timeout,
};

use crate::{
    Address, LinkError,
    connect::without_internet,
    fetch::{self, Answered, Request, exchange},
    landing::Landing,
    shared::moment,
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-sign-in";
const LARGEST_ANSWER: usize = 64 * 1024;
const CLOUDFLARE_ANSWERS_WITHIN: Duration = Duration::from_secs(15);
const THE_BROWSER_IS_THANKED_WITHIN: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WayBack {
    Loopback,
    AppLink(String),
}

pub struct SignIn {
    page: Receiver<String>,
    pass: Receiver<Result<CloudflarePass, LinkError>>,
    gate: Arc<Mutex<Gate>>,
    cancel: watch::Sender<bool>,
}

enum Gate {
    Loopback,
    Starting,
    Waiting {
        errand: Arc<Errand>,
        answer: oneshot::Sender<Result<Secret, CloudflareError>>,
    },
    Answered,
    TooLate(Duration),
}

impl Drop for SignIn {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl SignIn {
    pub const LASTS: Duration = Duration::from_mins(5);

    pub fn start(away: Address, way_back: WayBack, lasts: Duration) -> Result<Self, LinkError> {
        let trust = Trust::in_public_authorities()?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (shows, page) = bounded(1);
        let (answer, pass) = bounded(1);
        let (cancel, mut cancelled) = watch::channel(false);
        let gate = Arc::new(Mutex::new(match &way_back {
            WayBack::Loopback => Gate::Loopback,
            WayBack::AppLink(_) => Gate::Starting,
        }));
        let held_gate = Arc::clone(&gate);

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(async {
                    select! {
                        signed_in = sign_in(&away, &way_back, &trust, lasts, &shows, &held_gate) => {
                            let _nobody_waits_any_more = answer.try_send(signed_in);
                        }

                        _ = cancelled.wait_for(|cancelled| *cancelled) => {}
                        () = answer.closed() => {}
                    }
                });
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self {
            page,
            pass,
            gate,
            cancel,
        })
    }

    pub async fn page(&self) -> Option<String> {
        self.page.recv().await.ok()
    }

    pub fn page_blocking(&self) -> Option<String> {
        self.page.recv_blocking().ok()
    }

    pub fn answer(&self, url: &str) -> Result<(), CloudflareError> {
        let mut gate = self.gate.lock();

        match &*gate {
            Gate::Loopback | Gate::Starting => Err(CloudflareError::AnotherSignIn),
            Gate::Answered => Err(CloudflareError::AlreadyAnswered),
            Gate::TooLate(lasts) => Err(CloudflareError::NobodyCame(*lasts)),

            Gate::Waiting { errand, .. } => {
                let answered = errand.is_answered_by_link(url);

                if matches!(answered, Err(CloudflareError::AnotherSignIn)) {
                    return Err(CloudflareError::AnotherSignIn);
                }

                if let Gate::Waiting { answer, .. } = mem::replace(&mut *gate, Gate::Answered) {
                    let _nobody_waits_any_more = answer.send(answered);
                }

                Ok(())
            }
        }
    }

    pub fn cancel(&self) {
        self.cancel.send_replace(true);
    }

    pub async fn finish(self) -> Result<CloudflarePass, LinkError> {
        self.pass
            .recv()
            .await
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }

    pub fn finish_blocking(&self) -> Result<CloudflarePass, LinkError> {
        self.pass
            .recv_blocking()
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }
}

async fn sign_in(
    away: &Address,
    way_back: &WayBack,
    trust: &Trust,
    lasts: Duration,
    shows: &Sender<String>,
    gate: &Mutex<Gate>,
) -> Result<CloudflarePass, LinkError> {
    if !away.is_protected_on_the_way() {
        return Err(CloudflareError::Unprotected.into());
    }

    if let WayBack::AppLink(link) = way_back
        && !is_valid_app_link(link)
    {
        return Err(CloudflareError::UnfitAppLink.into());
    }

    let described = ask(away, Entrance::PATH, None, trust).await?;
    let entrance = Entrance::read(described.status, &described.body)?;

    protected(&entrance.authorization_endpoint, away)?;
    protected(&entrance.token_endpoint, away)?;

    match way_back {
        WayBack::Loopback => {
            Box::pin(sign_in_at_loopback(away, entrance, trust, lasts, shows)).await
        }

        WayBack::AppLink(link) => {
            sign_in_by_app_link(away, entrance, link, trust, lasts, shows, gate).await
        }
    }
}

async fn sign_in_at_loopback(
    away: &Address,
    entrance: Entrance,
    trust: &Trust,
    lasts: Duration,
    shows: &Sender<String>,
) -> Result<CloudflarePass, LinkError> {
    let landing = Landing::open().await.map_err(LinkError::NotListening)?;
    let comes_back_to = landing.comes_back_to();
    let client = register(&entrance, &comes_back_to, away, trust).await?;

    let errand = Errand::new(
        entrance,
        client,
        away.origin(),
        comes_back_to,
        [random()?, random()?],
    );

    let _nobody_waits_any_more = shows.try_send(errand.page());
    let (found, mut answers) = mpsc::channel(1);
    let thanked = Notify::new();

    let mut browsers = pin!(landing.answer_browsers(&errand, found, &thanked));

    let code = select! {
        () = &mut browsers => return Err(LinkError::ServerLeft),
        answer = timeout(lasts, answers.recv()) => match answer {
            Ok(Some(answer)) => answer,
            Ok(None) | Err(_) => return Err(CloudflareError::NobodyCame(lasts).into()),
        },
    };

    let code = code?;
    let exchanged = exchange_code(&errand, &code, away, trust);
    let with_a_moment_for_the_browser = async {
        let (exchanged, _it_may_never_ask_for_the_thanks) = tokio::join!(
            exchanged,
            timeout(THE_BROWSER_IS_THANKED_WITHIN, thanked.notified())
        );

        exchanged
    };

    select! {
        () = &mut browsers => Err(LinkError::ServerLeft),
        exchanged = with_a_moment_for_the_browser => exchanged,
    }
}

async fn sign_in_by_app_link(
    away: &Address,
    entrance: Entrance,
    link: &str,
    trust: &Trust,
    lasts: Duration,
    shows: &Sender<String>,
    gate: &Mutex<Gate>,
) -> Result<CloudflarePass, LinkError> {
    let client = register(&entrance, link, away, trust).await?;
    let errand = Arc::new(Errand::new(
        entrance,
        client,
        away.origin(),
        link.to_owned(),
        [random()?, random()?],
    ));
    let (answer, answers) = oneshot::channel();

    *gate.lock() = Gate::Waiting {
        errand: Arc::clone(&errand),
        answer,
    };

    let _nobody_waits_any_more = shows.try_send(errand.page());

    let Ok(Ok(code)) = timeout(lasts, answers).await else {
        let mut gate = gate.lock();

        if matches!(*gate, Gate::Waiting { .. }) {
            *gate = Gate::TooLate(lasts);
        }

        return Err(CloudflareError::NobodyCame(lasts).into());
    };

    exchange_code(&errand, &code?, away, trust).await
}

async fn exchange_code(
    errand: &Errand,
    code: &Secret,
    away: &Address,
    trust: &Trust,
) -> Result<CloudflarePass, LinkError> {
    let (address, path) = protected(errand.token_endpoint(), away)?;

    let answered = ask(&address, &path, Some(&errand.exchange(code)), trust).await?;

    Ok(errand.granted(answered.status, &answered.body, moment())?)
}

async fn register(
    entrance: &Entrance,
    comes_back_to: &str,
    away: &Address,
    trust: &Trust,
) -> Result<String, LinkError> {
    let registry = entrance
        .registration_endpoint
        .as_deref()
        .ok_or(CloudflareError::NotOffered)?;
    let (address, path) = protected(registry, away)?;

    let post = Entrance::registration(comes_back_to);
    let answered = ask(&address, &path, Some(&post), trust).await?;

    Ok(Entrance::registered(answered.status, &answered.body)?)
}

fn is_valid_app_link(link: &str) -> bool {
    let Some((scheme, rest)) = link.split_once("://") else {
        return false;
    };
    let valid_scheme = !scheme.is_empty()
        && !scheme.eq_ignore_ascii_case("http")
        && scheme.as_bytes()[0].is_ascii_alphabetic()
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'));
    let valid_rest = !rest.is_empty()
        && !rest.contains(['?', '#'])
        && rest.bytes().all(|byte| byte.is_ascii_graphic());

    valid_scheme && valid_rest
}

fn protected(url: &str, away: &Address) -> Result<(Address, String), CloudflareError> {
    Address::split_off(url)
        .filter(|(address, _)| {
            address.is_secure() || (address.is_on_this_computer() && away.is_on_this_computer())
        })
        .ok_or(CloudflareError::Unprotected)
}

async fn ask(
    address: &Address,
    path: &str,
    post: Option<&Post>,
    trust: &Trust,
) -> Result<Answered, LinkError> {
    let errand = post.map_or(fetch::Errand::Whole, fetch::Errand::from);
    let request = Request {
        address,
        path,
        pass: None,
        errand: &errand,
        largest: LARGEST_ANSWER,
        limit: CLOUDFLARE_ANSWERS_WITHIN,
    };

    timeout(CLOUDFLARE_ANSWERS_WITHIN, exchange(&request, trust))
        .await
        .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))
        .map_err(without_internet)
}

fn random() -> Result<[u8; 32], LinkError> {
    let mut random = [0; 32];

    getrandom::fill(&mut random)?;
    Ok(random)
}
