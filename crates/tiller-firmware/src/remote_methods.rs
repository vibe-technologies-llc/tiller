use std::any::Any;

use serde_json::{Map, Value};
use tokio::sync::broadcast::Receiver;

use crate::{FirmwareError, events::next_of};

pub type Arguments = Map<String, Value>;

#[derive(Debug)]
pub struct RemoteMethod {
    registration: Registration,
    calls: RemoteCalls,
}

impl RemoteMethod {
    pub fn new(
        name: String,
        calls: Receiver<Arguments>,
        registered_until_dropped: impl Send + Sync + 'static,
    ) -> Self {
        Self {
            registration: Registration {
                name,
                _registered_until_dropped: Box::new(registered_until_dropped),
            },
            calls: RemoteCalls(calls),
        }
    }

    pub fn name(&self) -> &str {
        &self.registration.name
    }

    pub async fn next(&mut self) -> Result<Arguments, FirmwareError> {
        self.calls.next().await
    }

    pub fn split(self) -> (Registration, RemoteCalls) {
        (self.registration, self.calls)
    }
}

#[derive(Debug)]
pub struct RemoteCalls(Receiver<Arguments>);

impl RemoteCalls {
    pub async fn next(&mut self) -> Result<Arguments, FirmwareError> {
        next_of(&mut self.0).await
    }
}

#[derive(Debug)]
#[must_use = "the name is given back when it is dropped"]
pub struct Registration {
    name: String,
    _registered_until_dropped: Box<dyn Any + Send + Sync>,
}
