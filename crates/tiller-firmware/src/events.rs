use std::any::Any;

use tiller_protocol::KlippyState;
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::FirmwareError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FirmwareEvent {
    State { state: KlippyState, reason: String },
    Output { line: String },
}

#[derive(Debug)]
pub struct Events {
    receiver: Receiver<FirmwareEvent>,
    _kept_until_dropped: Box<dyn Any + Send + Sync>,
}

impl Events {
    pub fn new(
        receiver: Receiver<FirmwareEvent>,
        kept_until_dropped: impl Send + Sync + 'static,
    ) -> Self {
        Self {
            receiver,
            _kept_until_dropped: Box::new(kept_until_dropped),
        }
    }

    pub async fn next(&mut self) -> Result<FirmwareEvent, FirmwareError> {
        next_of(&mut self.receiver).await
    }
}

pub async fn next_of<T: Clone>(receiver: &mut Receiver<T>) -> Result<T, FirmwareError> {
    receiver.recv().await.map_err(|error| match error {
        RecvError::Closed => FirmwareError::Disconnected,
        RecvError::Lagged(count) => FirmwareError::Missed { count },
    })
}
