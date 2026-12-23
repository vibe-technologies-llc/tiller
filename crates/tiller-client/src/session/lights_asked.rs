use std::collections::HashMap;

use tiller_protocol::{StatusTree, calls::printer::Acknowledged};

use crate::{Light, Ticket};

#[derive(Default)]
pub struct LightsAsked(HashMap<String, Asked>);

struct Asked {
    light: Light,
    ticket: Ticket<Acknowledged>,
}

impl Asked {
    fn was_refused(&self) -> bool {
        matches!(self.ticket.outcome(), Some(Err(_)))
    }
}

impl LightsAsked {
    pub fn ask(&mut self, light: Light, ticket: Ticket<Acknowledged>) {
        self.0.insert(light.object.clone(), Asked { light, ticket });
    }

    pub fn get(&self, object: &str) -> Option<&Light> {
        self.0
            .get(object)
            .filter(|asked| !asked.was_refused())
            .map(|asked| &asked.light)
    }

    pub fn reported(&mut self, status: &StatusTree) {
        self.0
            .retain(|object, asked| asked.ticket.is_waiting() || status.raw(object).is_none());
    }
}
