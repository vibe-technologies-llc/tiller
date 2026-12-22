use std::collections::{HashMap, hash_map::Entry};

use parking_lot::Mutex;
use serde_json::{Map, Value};
use tokio::sync::broadcast::{self, Receiver, Sender};

use crate::{Klippy, KlippyError, events::next_of};

const CALLS_KEPT: usize = 256;

pub type Arguments = Map<String, Value>;

#[derive(Debug, Default)]
pub struct RemoteMethods(Mutex<HashMap<String, Sender<Arguments>>>);

impl RemoteMethods {
    pub fn add(&self, name: &str) -> Result<Receiver<Arguments>, KlippyError> {
        match self.0.lock().entry(name.to_owned()) {
            Entry::Occupied(taken) => Err(KlippyError::RemoteMethodTaken {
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
pub struct RemoteMethod {
    pub(crate) klippy: Klippy,
    pub(crate) name: String,
    pub(crate) receiver: Receiver<Arguments>,
}

impl RemoteMethod {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub async fn next(&mut self) -> Result<Arguments, KlippyError> {
        next_of(&mut self.receiver).await
    }
}

impl Drop for RemoteMethod {
    fn drop(&mut self) {
        self.klippy.link.remote_methods.remove(&self.name);
    }
}
