use std::collections::BTreeSet;

use crate::{CallError, CallId};

#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub topics: BTreeSet<Topic>,
    pub objects: BTreeSet<String>,
    pub answers: Vec<Answer>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Phase,
    Klippy,
    PrintedFile,
    Temperatures,
    Console,
    Prints,
    Files,
    Queue,
    Setup,
    Ways,
    Power,
    Checks,
    Mesh,
    Machine,
    Load,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub call: CallId,
    pub method: &'static str,
    pub problem: Option<CallError>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.topics.is_empty() && self.objects.is_empty() && self.answers.is_empty()
    }

    pub fn is_about(&self, topic: Topic) -> bool {
        self.topics.contains(&topic)
    }

    pub fn touches(&self, object: &str) -> bool {
        self.objects.contains(object)
    }

    pub(crate) fn note(&mut self, topic: Topic) {
        self.topics.insert(topic);
    }
}
