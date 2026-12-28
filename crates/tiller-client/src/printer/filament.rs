use tiller_protocol::{StatusTree, objects};

use super::names;
use crate::{
    Action, Session, Tone,
    tell_apart::{Named, tell_apart},
};

const SENSOR_KINDS: [&str; 2] = ["filament_switch_sensor", "filament_motion_sensor"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilamentSensor {
    pub object: String,
    pub name: String,
    pub is_enabled: bool,
    pub has_filament: bool,
}

impl FilamentSensor {
    pub const TITLE: &str = "Filament sensors";

    pub fn all(session: &Session) -> Vec<Self> {
        let mut all = session.known().printer.filament_sensors().to_vec();

        tell_apart(&mut all);
        all
    }

    pub fn turned(&self, is_on: bool) -> Action {
        Action::SwitchFilamentSensor {
            object: self.object.clone(),
            is_on,
        }
    }

    pub fn refusal(&self, session: &Session) -> Option<String> {
        session
            .offer(&self.turned(false))
            .reason()
            .map(ToString::to_string)
    }

    pub fn examples() -> Vec<Self> {
        let sensor = |object: &str, is_enabled, has_filament| Self {
            object: object.to_owned(),
            name: names::display_name(object),
            is_enabled,
            has_filament,
        };

        vec![
            sensor("filament_switch_sensor runout", true, true),
            sensor("filament_motion_sensor clog", true, false),
            sensor("filament_switch_sensor spare_spool", false, false),
        ]
    }

    pub fn words(&self) -> &'static str {
        match (self.is_enabled, self.has_filament) {
            (false, _) => "Off",
            (true, true) => "Filament",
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

impl Named for FilamentSensor {
    fn object(&self) -> &str {
        &self.object
    }

    fn name(&mut self) -> &mut String {
        &mut self.name
    }
}
