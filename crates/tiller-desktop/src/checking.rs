use std::{sync::Arc, time::Duration};

use gpui::AsyncApp;
use tiller_client::{Credential, Phase, Rejection, Session};
use tiller_link::{Address, Link, LinkError, Standing, Updates};

use crate::connection::open_a_link;

const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub enum Verdict {
    Answers {
        hostname: Option<String>,
        credential: Option<Credential>,
    },
    WantsAKey {
        rejection: Option<Rejection>,
    },
    TurnsAway {
        words: String,
    },
    OutOfReach(Arc<LinkError>),
}

pub async fn check(address: Address, credential: Option<Credential>, cx: &AsyncApp) -> Verdict {
    let (link, updates) = match open_a_link(&address, credential) {
        Ok(opened) => opened,
        Err(problem) => return Verdict::OutOfReach(Arc::new(problem)),
    };

    let link = Arc::new(link);
    let impatient = Arc::clone(&link);
    let background = cx.background_executor().clone();

    let _giving_up = cx.background_executor().spawn(async move {
        background.timer(PATIENCE).await;
        impatient.close();
    });

    listen(&link, &updates)
        .await
        .unwrap_or_else(|| Verdict::OutOfReach(Arc::new(LinkError::TimedOut(address))))
}

async fn listen(link: &Link, updates: &Updates) -> Option<Verdict> {
    loop {
        if let Some(verdict) = judge(link) {
            return Some(verdict);
        }

        updates.next().await?;
    }
}

fn judge(link: &Link) -> Option<Verdict> {
    if let Standing::Waiting { problem, .. } = link.standing() {
        return Some(Verdict::OutOfReach(problem));
    }

    link.read(judge_the_answers)
}

fn judge_the_answers(session: &Session) -> Option<Verdict> {
    match session.phase() {
        Phase::Offline | Phase::Opening => None,

        Phase::Waiting | Phase::Live => Some(match session.rejection() {
            Some(rejection) => Verdict::WantsAKey {
                rejection: Some(rejection.clone()),
            },

            None => Verdict::Answers {
                hostname: session.hostname().map(str::to_owned),
                credential: session.credential().cloned(),
            },
        }),

        Phase::Refused if session.wants_a_key() => Some(Verdict::WantsAKey {
            rejection: session.rejection().cloned(),
        }),

        Phase::Refused => Some(Verdict::TurnsAway {
            words: session
                .refusal()
                .map_or_default(|refusal| refusal.message.trim().to_owned()),
        }),
    }
}
