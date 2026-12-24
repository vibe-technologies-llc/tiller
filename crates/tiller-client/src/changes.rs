use std::collections::BTreeSet;

use crate::{CallError, CallId, Notice};

#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub topics: BTreeSet<Topic>,
    pub objects: BTreeSet<String>,
    pub answers: Vec<Answer>,
    pub told: Vec<Notice>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Phase,
    Klippy,
    PrintedFile,
    Temperatures,
    Sensors,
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
    Timelapse,
    Cameras,
    Spools,
    Lights,
    Receivers,
    Users,
    ApiKey,
    Settings,
    Units,
    Updates,
    UpdateSteps,
    Extent,
}

#[derive(Clone, Debug)]
pub struct Answer {
    pub call: CallId,
    pub method: &'static str,
    pub problem: Option<CallError>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.topics.is_empty()
            && self.objects.is_empty()
            && self.answers.is_empty()
            && self.told.is_empty()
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
