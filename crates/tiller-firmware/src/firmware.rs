use std::{fmt::Debug, pin::Pin};

use serde_json::Value;
use tiller_protocol::calls::printer::{ObjectSelection, ObjectStatus};
use tokio::sync::watch;

use crate::{Events, FirmwareError, Hold, RemoteMethod, Snapshot, Subscription};

pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, FirmwareError>> + Send>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request<'a> {
    Info,
    ListObjects,
    GcodeHelp,
    QueryEndstops,
    RunScript(&'a str),
    Pause,
    Resume,
    Cancel,
}

pub trait Firmware: Debug + Send + Sync + 'static {
    fn snapshot(&self) -> watch::Ref<'_, Snapshot>;

    fn watch(&self) -> watch::Receiver<Snapshot>;

    fn ask(&self, request: Request<'_>) -> Answer<Value>;

    fn query(&self, objects: ObjectSelection) -> Answer<ObjectStatus>;

    fn emergency_stop(&self) -> Answer<Value>;

    fn follow(&self, objects: ObjectSelection) -> Subscription;

    fn events(&self) -> Events;

    fn register_remote_method(&self, name: &str) -> Result<RemoteMethod, FirmwareError>;

    fn subscribe(
        &self,
        objects: ObjectSelection,
    ) -> Pin<Box<dyn Future<Output = Subscription> + Send>> {
        Box::pin(self.follow(objects).begun())
    }

    fn hold(&self, objects: ObjectSelection) -> Hold {
        Hold::new(self.follow(objects))
    }
}

impl dyn Firmware {
    pub fn read<T>(&self, look: impl FnOnce(&Snapshot) -> T) -> T {
        look(&self.snapshot())
    }
}
