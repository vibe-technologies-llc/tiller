use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Serialize;
use serde_json::{Map, Value};
use tiller_protocol::{
    StatusTree,
    calls::printer::{ObjectSelection, ObjectStatus},
};
use tokio::{sync::watch, task::AbortHandle};

use crate::{
    Bridge, Call, Events, KlippyError, RemoteMethod, Snapshot, Subscription,
    board::NoParams,
    calls::Priority,
    connection::keep_connected,
    link::Link,
    selection::Selection,
    socket::connect,
    subscription::{Hold, Slot},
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

    pub async fn query(&self, objects: ObjectSelection) -> Result<ObjectStatus, KlippyError> {
        let query = Query {
            objects: self.link.within_reach(objects),
        };
        let status = self.send("objects/query", &query, Priority::InTurn).await?;

        Ok(serde_json::from_value(status)?)
    }

    pub fn emergency_stop(&self) -> Call {
        self.send("emergency_stop", &NoParams {}, Priority::EmergencyStop)
    }

    pub fn watch(&self) -> watch::Receiver<Snapshot> {
        self.link.snapshot.subscribe()
    }

    pub fn read<T>(&self, look: impl FnOnce(&Snapshot) -> T) -> T {
        look(&self.link.snapshot.borrow())
    }

    pub fn events(&self) -> Events {
        Events {
            receiver: self.link.events.subscribe(),
            _klippy: self.clone(),
        }
    }

    pub async fn subscribe(&self, objects: ObjectSelection) -> Subscription {
        let mut subscription = self.enter(objects);

        subscription.initial = subscription.next().await;
        subscription
    }

    pub fn hold(&self, objects: ObjectSelection) -> Hold {
        Hold {
            _subscription: self.enter(objects),
        }
    }

    fn enter(&self, objects: ObjectSelection) -> Subscription {
        let slot = Arc::<Slot>::default();

        Subscription {
            id: self.link.enter(objects, Arc::clone(&slot)),
            klippy: self.clone(),
            slot,
            initial: ObjectStatus {
                eventtime: 0.0,
                status: StatusTree::default(),
            },
        }
    }

    pub fn register_remote_method(&self, name: &str) -> Result<RemoteMethod, KlippyError> {
        let receiver = self.link.remote_methods.add(name)?;

        self.link.ask_for_remote_method(name);

        Ok(RemoteMethod::new(self.clone(), name.to_owned(), receiver))
    }

    pub async fn bridge(&self) -> Result<Bridge, KlippyError> {
        if !self.link.calls.is_open() {
            return Err(KlippyError::Disconnected);
        }

        let (reader, writer) = connect(&self.link.path).await?;

        Ok(Bridge { reader, writer })
    }

    fn send(&self, method: &str, params: &impl Serialize, priority: Priority) -> Call {
        let (id, reply) = self.link.calls.call(method, params, priority);

        Call {
            klippy: self.clone(),
            id,
            reply,
        }
    }
}
