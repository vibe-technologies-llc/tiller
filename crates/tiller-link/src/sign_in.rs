use std::{pin::pin, thread, time::Duration};

use async_channel::{Receiver, Sender, bounded};
use tiller_client::{CloudflareError, CloudflarePass, Entrance, Errand, Post};
use tokio::{
    runtime::Builder,
    select,
    sync::{Notify, mpsc},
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

pub struct SignIn {
    page: Receiver<String>,
    pass: Receiver<Result<CloudflarePass, LinkError>>,
}

impl SignIn {
    pub const LASTS: Duration = Duration::from_mins(5);

    pub fn start(away: Address, lasts: Duration) -> Result<Self, LinkError> {
        let trust = Trust::in_public_authorities()?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (shows, page) = bounded(1);
        let (answer, pass) = bounded(1);

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(async {
                    select! {
                        signed_in = sign_in(&away, &trust, lasts, &shows) => {
                            let _nobody_waits_any_more = answer.try_send(signed_in);
                        }

                        () = answer.closed() => {}
                    }
                });
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self { page, pass })
    }

    pub async fn page(&self) -> Option<String> {
        self.page.recv().await.ok()
    }

    pub async fn finish(self) -> Result<CloudflarePass, LinkError> {
        self.pass
            .recv()
            .await
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }
}

async fn sign_in(
    away: &Address,
    trust: &Trust,
    lasts: Duration,
    shows: &Sender<String>,
) -> Result<CloudflarePass, LinkError> {
    if !away.is_protected_on_the_way() {
        return Err(CloudflareError::Unprotected.into());
    }

    let described = ask(away, Entrance::PATH, None, trust).await?;
    let entrance = Entrance::read(described.status, &described.body)?;

    protected(&entrance.authorization_endpoint, away)?;
    protected(&entrance.token_endpoint, away)?;

    let landing = Landing::open().await.map_err(LinkError::NotListening)?;
    let client = register(&entrance, &landing, away, trust).await?;

    let errand = Errand::new(
        entrance,
        client,
        away.origin(),
        landing.comes_back_to(),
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

    let exchanged = async {
        let (address, path) = protected(errand.token_endpoint(), away)?;

        let answered = ask(&address, &path, Some(&errand.exchange(&code?)), trust).await?;

        Ok(errand.granted(answered.status, &answered.body, moment())?)
    };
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

async fn register(
    entrance: &Entrance,
    landing: &Landing,
    away: &Address,
    trust: &Trust,
) -> Result<String, LinkError> {
    let registry = entrance
        .registration_endpoint
        .as_deref()
        .ok_or(CloudflareError::NotOffered)?;
    let (address, path) = protected(registry, away)?;

    let post = Entrance::registration(&landing.comes_back_to());
    let answered = ask(&address, &path, Some(&post), trust).await?;

    Ok(Entrance::registered(answered.status, &answered.body)?)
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
