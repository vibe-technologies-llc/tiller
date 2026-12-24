use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Serialize;
use serde_json::{Map, Value};
use tiller_firmware::{FirmwareError, Snapshot};
use tokio::{sync::watch, task::AbortHandle};

use crate::{
    Bridge, Call, KlippyError, calls::Priority, connection::keep_connected, link::Link,
    selection::Selection, socket::connect,
};

#[derive(Debug, Serialize)]
pub struct Query {
    pub objects: Selection,
}

#[derive(Debug)]
struct Keeper(AbortHandle);

impl Drop for Keeper {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[derive(Clone, Debug)]
pub struct Klippy {
    pub(crate) link: Arc<Link>,
    _keeper: Arc<Keeper>,
}

impl Klippy {
    pub fn start(path: impl Into<PathBuf>) -> Self {
        let link = Arc::new(Link::new(path.into()));
        let keeper = tokio::spawn(keep_connected(Arc::clone(&link)));

        Self {
            link,
            _keeper: Arc::new(Keeper(keeper.abort_handle())),
        }
    }

    pub fn path(&self) -> &Path {
        &self.link.path
    }

    pub fn call(&self, method: &str, params: &Map<String, Value>) -> Call {
        self.send(method, params, Priority::InTurn)
    }

    pub fn watch(&self) -> watch::Receiver<Snapshot> {
        self.link.snapshot.subscribe()
    }

    pub fn read<T>(&self, look: impl FnOnce(&Snapshot) -> T) -> T {
        look(&self.link.snapshot.borrow())
    }

    pub async fn bridge(&self) -> Result<Bridge, KlippyError> {
        if !self.link.calls.is_open() {
            return Err(FirmwareError::Disconnected.into());
        }

        let (reader, writer) = connect(&self.link.path).await?;

        Ok(Bridge { reader, writer })
    }

    pub(crate) fn send(&self, method: &str, params: &impl Serialize, priority: Priority) -> Call {
        let (id, reply) = self.link.calls.call(method, params, priority);

        Call {
            klippy: self.clone(),
            id,
            reply,
        }
    }
}
