use std::collections::BTreeMap;

use serde_json::{Map, Value};
use tiller_protocol::KlippyState;

use crate::{connection::Fields, klippy::Klippy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edition {
    pub state: KlippyState,
    pub changes: u64,
}

pub struct Sight<'a> {
    klippy: &'a Klippy,
    seen: BTreeMap<String, Fields>,
}

impl<'a> Sight<'a> {
    pub fn of(klippy: &'a Klippy) -> Self {
        Self {
            klippy,
            seen: BTreeMap::new(),
        }
    }

    pub fn edition(&self, name: &str) -> Option<Edition> {
        self.klippy.edition(name)
    }

    pub fn fields(&mut self, name: &str) -> &Fields {
        self.seen
            .entry(name.to_owned())
            .or_insert_with(|| fields_of(self.klippy, name))
    }
}

pub fn fields_of(klippy: &Klippy, name: &str) -> Fields {
    match klippy.object(name) {
        Some(Value::Object(fields)) => fields,
        _ => Map::new(),
    }
}
