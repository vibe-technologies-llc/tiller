mod expression;
mod pieces;
mod rendering;

use self::{
    expression::{Found, Worth},
    rendering::{Asked, Rendering},
};
use crate::power::Switch;

const COMMAND: &str = "command";
const PAYLOAD: &str = "payload";

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub path: Option<String>,
    pub scale: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    pub parameter: String,
    pub reading: Option<Reading>,
}

pub fn fixed_text(template: &str) -> Option<String> {
    Rendering::of(template, [], Asked::Text)?.text()
}

pub fn payload_that_switches(template: &str, to: Switch) -> Option<String> {
    let command = Worth::Text(to.to_string());

    Rendering::of(template, [(COMMAND, command)], Asked::Text)?.text()
}

pub fn where_the_state_is(template: &str) -> Option<Reading> {
    let payload = Worth::Found(Found::default());
    let found = Rendering::of(template, [(PAYLOAD, payload)], Asked::Text)?.found()?;

    let is_told_as_it_is = !found.is_a_number && found.is_json != found.keys.is_empty();

    is_told_as_it_is.then(|| Reading::from(found))
}

pub fn measurements_in(template: &str) -> Option<Vec<Measurement>> {
    let payload = Worth::Found(Found::default());
    let rendered = Rendering::of(template, [(PAYLOAD, payload)], Asked::Measurements)?;

    rendered.measurements()
}

impl From<Found> for Reading {
    fn from(found: Found) -> Self {
        Self {
            path: (!found.keys.is_empty()).then(|| found.keys.join(".")),
            scale: found.scale,
        }
    }
}

#[cfg(test)]
mod tests;
