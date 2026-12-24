use std::{thread, time::Duration};

use async_channel::{Receiver, bounded};
use tiller_client::{Likeness, Recognition, Verdict};
use tokio::{runtime::Builder, time::timeout};

use crate::{Address, LinkError, connect::connect, roads::recognise, trust::Trust};

const THREAD_NAME: &str = "tiller-look-over";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub verdict: Verdict,
    pub is_proven: bool,
}

pub struct LookOver(Receiver<Result<Seen, LinkError>>);

impl LookOver {
    pub fn start(address: Address, known: Likeness, limit: Duration) -> Result<Self, LinkError> {
        let trust = Trust::in_public_authorities()?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (answer, answered) = bounded(1);

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                let seen = runtime.block_on(look_over(&address, known, &trust, limit));
                let _nobody_may_be_waiting = answer.try_send(seen);

                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        Ok(Self(answered))
    }

    pub async fn finish(self) -> Result<Seen, LinkError> {
        self.0
            .recv()
            .await
            .unwrap_or_else(|_| Err(LinkError::ServerLeft))
    }
}

async fn look_over(
    address: &Address,
    known: Likeness,
    trust: &Trust,
    limit: Duration,
) -> Result<Seen, LinkError> {
    let mut socket = connect(address, trust, limit).await?;
    let mut recognition = Recognition::of(known);

    let verdict = timeout(limit, recognise(&mut recognition, &mut socket, address))
        .await
        .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))?;

    Ok(Seen {
        verdict,
        is_proven: recognition.is_proven(),
    })
}
