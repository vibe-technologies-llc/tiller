use std::{convert::Infallible, future::pending, pin::pin, sync::Arc, time::Duration};

use futures_util::{
    SinkExt as _, StreamExt as _,
    future::{Either, select},
};
use tiller_client::{
    Backoff, CloudflarePass, GoodFor, Place, Recognition, Relocation, Staying, TheKey, Verdict,
};
use tokio::{
    select,
    time::{sleep, timeout},
};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    Address, LinkError, Timing,
    connect::{Socket, connect, connect_through_cloudflare},
    fetch::{Errand, Request, exchange},
    renewal::Renewal,
    shared::{Identity, Shared, Showing, moment},
    trust::Trust,
};

const WHERE_THE_DOOR_SAYS_WHY: &str = "/access/info";
const LARGEST_REFUSAL: usize = 64 * 1024;
const LONGEST_SLEEP: Duration = Duration::from_mins(1);
const SHORTEST_SLEEP: Duration = Duration::from_secs(30);

pub struct Roads {
    shared: Arc<Shared>,
    home: Option<Address>,
    away: Option<Address>,
    trust: Trust,
    pub timing: Timing,
    renewal: Renewal,
}

pub struct Opened {
    pub socket: Socket,
    pub address: Address,
    pub place: Place,
    pub showing: Showing,
    pub identity: Identity,
}

impl Roads {
    pub fn new(
        shared: Arc<Shared>,
        address: Address,
        away: Option<Address>,
        trust: Trust,
        timing: Timing,
    ) -> Self {
        Self {
            renewal: Renewal::new(
                Arc::clone(&shared),
                trust.in_public_authorities_alone(),
                timing.connecting,
            ),
            home: (away.as_ref() != Some(&address)).then_some(address),
            shared,
            away,
            trust,
            timing,
        }
    }

    pub fn are_two(&self) -> bool {
        self.home.is_some() && self.away.is_some()
    }

    pub async fn open(&self) -> Result<Opened, LinkError> {
        let (home, away) = match (&self.home, &self.away) {
            (Some(home), Some(away)) => (home, away),
            (Some(home), None) => return self.recognised_at(home, self.timing.connecting).await,
            (None, Some(away)) => return self.through_the_tunnel_to(away).await,
            (None, None) => return Err(LinkError::ServerLeft),
        };

        let mut at_home = pin!(self.recognised_at(home, self.timing.home_answers_within));
        let mut from_outside = pin!(self.through_the_tunnel_to(away));

        let nowhere = |home, away| LinkError::NowhereFound {
            home: Arc::new(home),
            away: Arc::new(away),
        };

        match timeout(self.timing.home_alone, &mut at_home).await {
            Ok(Ok(opened)) => return Ok(opened),
            Ok(Err(problem)) => return from_outside.await.map_err(|away| nowhere(problem, away)),
            Err(_) => {}
        }

        match select(at_home, &mut from_outside).await {
            Either::Left((Ok(opened), _)) | Either::Right((Ok(opened), _)) => Ok(opened),

            Either::Left((Err(problem), from_outside)) => {
                from_outside.await.map_err(|away| nowhere(problem, away))
            }

            Either::Right((Err(problem), at_home)) => {
                at_home.await.map_err(|home| nowhere(home, problem))
            }
        }
    }

    pub async fn home_again(&self, place: Place) -> Opened {
        let Some(home) = self
            .home
            .as_ref()
            .filter(|_| place == Place::Away && self.away.is_some())
        else {
            return pending::<Opened>().await;
        };

        let mut rests = Backoff::new(self.timing.look_home_first, self.timing.look_home_longest);

        loop {
            let rest = rests.wait(u32::MAX);

            select! {
                () = sleep(rest) => {}
                () = self.shared.homesick() => rests.reset(),
            }

            if let Ok(opened) = self
                .recognised_at(home, self.timing.home_answers_within)
                .await
            {
                return opened;
            }
        }
    }

    pub async fn keep_the_pass_fresh(&self, place: Place) -> Infallible {
        if place == Place::Home {
            pending::<()>().await;
        }

        loop {
            let pass = self.shared.pass();
            let due = pass.as_ref().and_then(CloudflarePass::renew_at);
            let rest = due.map_or(LONGEST_SLEEP, |due| due.saturating_sub(moment()));

            sleep(rest.clamp(SHORTEST_SLEEP, LONGEST_SLEEP)).await;

            if let Some(pass) = self.shared.pass()
                && pass.good_for(moment()) == GoodFor::Renewing
            {
                let _it_is_tried_again_later = self.renewal.renew(pass).await;
            }
        }
    }

    async fn recognised_at(&self, home: &Address, limit: Duration) -> Result<Opened, LinkError> {
        let socket = connect(home, &self.trust, limit).await?;

        self.look_at(socket, home, Place::Home).await
    }

    async fn look_at(
        &self,
        mut socket: Socket,
        address: &Address,
        place: Place,
    ) -> Result<Opened, LinkError> {
        let known = self.shared.likeness().unwrap_or_default();
        let outside = place == Place::Away;

        if known.is_unknown() || (outside && known.public_key.is_none()) {
            return Ok(Opened {
                socket,
                address: address.clone(),
                place,
                showing: if outside || self.are_two() {
                    Showing::AKeyWhenAsked
                } else {
                    Showing::AKey
                },
                identity: Identity::Ask(challenge_number()?),
            });
        }

        let mut recognition = Recognition::of(known, challenge_number()?);

        let verdict = recognise(
            &mut recognition,
            &mut socket,
            address,
            self.timing.home_answers_within,
        )
        .await?;

        let has_a_key = self.shared.read(|session| session.credential().is_some());
        let has_a_pass = self.are_two() && self.shared.pass().is_some();

        let judged = Relocation::judge(verdict, recognition.is_proven(), has_a_key, has_a_pass);

        let showing = match judged {
            Ok(TheKey::AtOnce) if outside => Showing::AKeyWhenAsked,
            Ok(TheKey::AtOnce) => Showing::AKey,
            Ok(TheKey::WhenAsked) => Showing::AKeyWhenAsked,

            Err(Staying::AnotherPrinter) => {
                return Err(LinkError::AnotherPrinter {
                    address: address.clone(),
                    stranger: Box::new(recognition.into_stranger()),
                });
            }

            Err(Staying::AsksForAKeyAllOfASudden) => {
                return Err(LinkError::AsksForAKeyAllOfASudden(address.clone()));
            }

            Err(Staying::Unanswered) => return Err(LinkError::TimedOut(address.clone())),
        };

        Ok(Opened {
            socket,
            address: address.clone(),
            place,
            showing,
            identity: Identity::Checked {
                matched: recognition.is_proven(),
                key: recognition.into_public_key(),
            },
        })
    }

    async fn through_the_tunnel_to(&self, away: &Address) -> Result<Opened, LinkError> {
        let pass = self.pass_for_now().await?;

        let opened = match (self.try_the_tunnel(away, pass.as_ref()).await, pass) {
            (Err(LinkError::AsksToSignIn(_)), Some(pass)) => {
                let renewed = self.renewal.renew(pass).await?;

                self.try_the_tunnel(away, renewed.as_ref()).await
            }

            (tried, _) => tried,
        };

        opened.map_err(|problem| match problem {
            LinkError::AsksToSignIn(address) if self.shared.pass_was_over() => {
                LinkError::SignInOver(address)
            }

            problem => problem,
        })
    }

    async fn try_the_tunnel(
        &self,
        away: &Address,
        pass: Option<&CloudflarePass>,
    ) -> Result<Opened, LinkError> {
        let pass = pass
            .filter(|_| away.is_protected_on_the_way())
            .map(CloudflarePass::token);

        let trust = self.trust.in_public_authorities_alone();
        let tried = connect_through_cloudflare(away, &trust, self.timing.connecting, pass).await;

        let socket = match tried {
            Err(
                problem @ (LinkError::NotOnTheList(_) | LinkError::TurnedDown { status: 503, .. }),
            ) => {
                let request = Request {
                    address: away,
                    path: WHERE_THE_DOOR_SAYS_WHY,
                    pass,
                    errand: &Errand::Whole,
                    largest: LARGEST_REFUSAL,
                    limit: self.timing.connecting,
                };

                return Err(match exchange(&request, &trust).await {
                    Ok(answered) if matches!(answered.status, 403 | 503) => answered.refusal(away),

                    Ok(_) | Err(_) => problem,
                });
            }

            tried => tried?,
        };

        self.look_at(socket, away, Place::Away).await
    }

    async fn pass_for_now(&self) -> Result<Option<CloudflarePass>, LinkError> {
        let Some(pass) = self.shared.pass() else {
            return Ok(None);
        };

        match pass.good_for(moment()) {
            GoodFor::Now => Ok(Some(pass)),
            GoodFor::Renewing => self.renewal.renew(pass).await,

            GoodFor::Nothing => {
                self.shared.pass_is_over(&pass);
                Ok(None)
            }
        }
    }
}

pub fn challenge_number() -> Result<[u8; 32], LinkError> {
    let mut bytes = [0; 32];

    getrandom::fill(&mut bytes)?;
    Ok(bytes)
}

pub async fn recognise(
    recognition: &mut Recognition,
    socket: &mut Socket,
    home: &Address,
    limit: Duration,
) -> Result<Verdict, LinkError> {
    match timeout(limit, hear_out(recognition, socket, home)).await {
        Ok(heard) => heard,

        Err(_) => recognition
            .so_far()
            .ok_or_else(|| LinkError::TimedOut(home.clone())),
    }
}

async fn hear_out(
    recognition: &mut Recognition,
    socket: &mut Socket,
    home: &Address,
) -> Result<Verdict, LinkError> {
    let not_a_server = || LinkError::NotAPrintersServer(home.clone());

    for frame in recognition.frames().map_err(|_| not_a_server())? {
        socket
            .send(Message::text(frame))
            .await
            .map_err(|_| LinkError::ServerLeft)?;
    }

    while let Some(Ok(message)) = socket.next().await {
        if let Message::Text(text) = message
            && let Some(verdict) = recognition.received(&text).map_err(|_| not_a_server())?
        {
            return Ok(verdict);
        }
    }

    Err(LinkError::ServerLeft)
}
