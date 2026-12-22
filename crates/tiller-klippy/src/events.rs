use tiller_protocol::KlippyState;
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{Klippy, KlippyError};

pub const EVENTS_KEPT: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KlippyEvent {
    State { state: KlippyState, reason: String },
    Output { line: String },
}

#[derive(Debug)]
pub struct Events {
    pub(crate) receiver: Receiver<KlippyEvent>,
    pub(crate) _klippy: Klippy,
}

impl Events {
    pub async fn next(&mut self) -> Result<KlippyEvent, KlippyError> {
        next_of(&mut self.receiver).await
    }
}

pub async fn next_of<T: Clone>(receiver: &mut Receiver<T>) -> Result<T, KlippyError> {
    receiver.recv().await.map_err(|error| match error {
        RecvError::Closed => KlippyError::Disconnected,
        RecvError::Lagged(count) => KlippyError::Missed { count },
    })
}
