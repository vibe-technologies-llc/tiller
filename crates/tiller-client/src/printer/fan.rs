use tiller_protocol::{StatusTree, objects};

use super::names;
use crate::format;

const FAN_GENERIC: &str = "fan_generic";
const FAN_KINDS: [&str; 5] = [
    objects::FAN,
    FAN_GENERIC,
    "heater_fan",
    "controller_fan",
    "temperature_fan",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Fan {
    pub object: String,
    pub name: String,
    pub speed: f64,
    pub rpm: Option<f64>,
}

impl Fan {
    pub fn is_settable(&self) -> bool {
        self.is_part_fan() || names::kind(&self.object) == FAN_GENERIC
    }

    pub fn is_part_fan(&self) -> bool {
        self.object == objects::FAN
    }

    pub fn turns(&self) -> Option<String> {
        self.rpm.map(format::turns)
    }

    pub(super) fn is_one(object: &str) -> bool {
        FAN_KINDS.contains(&names::kind(object))
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let fan: objects::Fan = status.read(object)?;

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            speed: fan.speed,
            rpm: fan.rpm,
        })
    }

    pub(super) fn rank(&self) -> (u8, &str) {
        let group = if self.is_part_fan() {
            0
        } else if self.is_settable() {
            1
        } else {
            2
        };

        (group, &self.object)
    }
}
