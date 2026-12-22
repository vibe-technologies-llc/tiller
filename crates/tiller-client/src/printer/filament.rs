use tiller_protocol::{StatusTree, objects};

use super::names;

const SENSOR_KINDS: [&str; 2] = ["filament_switch_sensor", "filament_motion_sensor"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilamentSensor {
    pub object: String,
    pub name: String,
    pub is_enabled: bool,
    pub has_filament: bool,
}

impl FilamentSensor {
    pub(super) fn is_one(object: &str) -> bool {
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
