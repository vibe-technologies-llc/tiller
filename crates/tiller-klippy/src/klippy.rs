use std::{path::PathBuf, sync::Arc};

use serde_json::{Map, Value};
use tiller_protocol::{
    StatusTree,
    calls::printer::{ObjectSelection, ObjectStatus},
};
use tokio::{sync::watch, task::AbortHandle};

use crate::{
    Bridge, Call, Events, KlippyError, RemoteMethod, Snapshot, Subscription, calls::Priority,
    connection::keep_connected, link::Link, socket::connect, subscription::Slot,
};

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

    pub fn call(&self, method: &str, params: &Map<String, Value>) -> Call {
        self.send(method, params, Priority::InTurn)
    }

    pub fn emergency_stop(&self) -> Call {
        self.send("emergency_stop", &Map::new(), Priority::EmergencyStop)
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
        let slot = Arc::<Slot>::default();
        let mut subscription = Subscription {
            id: self.link.enter(objects, Arc::clone(&slot)),
            klippy: self.clone(),
            slot,
            initial: ObjectStatus {
                eventtime: 0.0,
                status: StatusTree::default(),
            },
        };

        subscription.initial = subscription.next().await;
        subscription
    }

    pub fn register_remote_method(&self, name: &str) -> Result<RemoteMethod, KlippyError> {
        let receiver = self.link.remote_methods.add(name)?;

        self.link.ask_for_remote_method(name);

        Ok(RemoteMethod {
            klippy: self.clone(),
            name: name.to_owned(),
            receiver,
        })
    }

    pub async fn bridge(&self) -> Result<Bridge, KlippyError> {
        if !self.link.calls.is_open() {
            return Err(KlippyError::Disconnected);
        }

        let (reader, writer) = connect(&self.link.path).await?;

        Ok(Bridge { reader, writer })
    }

    fn send(&self, method: &str, params: &Map<String, Value>, priority: Priority) -> Call {
        let (id, reply) = self.link.calls.call(method, params, priority);

        Call {
            klippy: self.clone(),
            id,
            reply,
        }
    }
}
