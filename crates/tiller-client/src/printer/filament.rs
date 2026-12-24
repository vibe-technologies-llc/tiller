use tiller_protocol::{StatusTree, objects};

use super::names;
use crate::Tone;

const SENSOR_KINDS: [&str; 2] = ["filament_switch_sensor", "filament_motion_sensor"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilamentSensor {
    pub object: String,
    pub name: String,
    pub is_enabled: bool,
    pub has_filament: bool,
}

impl FilamentSensor {
    pub fn words(&self) -> &'static str {
        match (self.is_enabled, self.has_filament) {
            (false, _) => "Not watching",
            (true, true) => "Filament loaded",
            (true, false) => "No filament",
        }
    }

    pub fn tone(&self) -> Tone {
        match (self.is_enabled, self.has_filament) {
            (false, _) => Tone::Quiet,
            (true, true) => Tone::Good,
            (true, false) => Tone::Warning,
        }
    }

    pub(crate) fn is_one(object: &str) -> bool {
        SENSOR_KINDS.contains(&names::kind(object))
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let sensor: objects::FilamentSensor = status.read(object)?;

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            is_enabled: sensor.enabled,
            has_filament: sensor.filament_detected,
        })
    }
}
