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
    registration: Registration,
    calls: RemoteCalls,
}

impl RemoteMethod {
    pub(crate) fn new(klippy: Klippy, name: String, receiver: Receiver<Arguments>) -> Self {
        Self {
            registration: Registration { klippy, name },
            calls: RemoteCalls(receiver),
        }
    }

    pub fn name(&self) -> &str {
        &self.registration.name
    }

    pub async fn next(&mut self) -> Result<Arguments, KlippyError> {
        self.calls.next().await
    }

    pub fn split(self) -> (Registration, RemoteCalls) {
        (self.registration, self.calls)
    }
}

#[derive(Debug)]
pub struct RemoteCalls(Receiver<Arguments>);

impl RemoteCalls {
    pub async fn next(&mut self) -> Result<Arguments, KlippyError> {
        next_of(&mut self.0).await
    }
}

#[derive(Debug)]
#[must_use = "the name is given back when it is dropped"]
pub struct Registration {
    klippy: Klippy,
    name: String,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.klippy.link.remote_methods.remove(&self.name);
    }
}
