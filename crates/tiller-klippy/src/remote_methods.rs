use std::collections::{HashMap, hash_map::Entry};

use parking_lot::Mutex;
use tiller_firmware::{Arguments, FirmwareError};
use tokio::sync::broadcast::{self, Receiver, Sender};

use crate::Klippy;

const CALLS_KEPT: usize = 256;

#[derive(Debug, Default)]
pub struct RemoteMethods(Mutex<HashMap<String, Sender<Arguments>>>);

impl RemoteMethods {
    pub fn add(&self, name: &str) -> Result<Receiver<Arguments>, FirmwareError> {
        match self.0.lock().entry(name.to_owned()) {
            Entry::Occupied(taken) => Err(FirmwareError::RemoteMethodTaken {
                name: taken.key().clone(),
            }),

            Entry::Vacant(free) => {
                let (sender, receiver) = broadcast::channel(CALLS_KEPT);

                free.insert(sender);
                Ok(receiver)
            }
        }
    }

    pub fn remove(&self, name: &str) {
        self.0.lock().remove(name);
    }

    pub fn names(&self) -> Vec<String> {
        self.0.lock().keys().cloned().collect()
    }

    pub fn deliver(&self, name: &str, arguments: Arguments) {
        if let Some(sender) = self.0.lock().get(name) {
            let _ = sender.send(arguments);
        }
    }
}

#[derive(Debug)]
pub struct TakenName {
    pub klippy: Klippy,
    pub name: String,
}

impl Drop for TakenName {
    fn drop(&mut self) {
        self.klippy.link.remote_methods.remove(&self.name);
    }
}
