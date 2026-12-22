use tiller_protocol::{
    StatusTree,
    objects::{self, ExtruderSettings, HeaterSettings, Heaters, TemperatureSensor},
};

use super::names;
use crate::Reading;

const HEATER_GENERIC: &str = "heater_generic";
const TEMPERATURE_FAN: &str = "temperature_fan";
const SENSOR_KINDS: [&str; 3] = ["temperature_sensor", "temperature_probe", TEMPERATURE_FAN];

#[derive(Clone, Debug, PartialEq)]
pub struct Heater {
    pub object: String,
    pub name: String,
    pub temperature: f64,
    pub target: f64,
    pub power: f64,
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
    pub extruder: Option<ExtruderLimits>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExtruderLimits {
    pub can_extrude: bool,
    pub coldest: Option<f64>,
    pub longest: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sensor {
    pub object: String,
    pub name: String,
    pub temperature: Option<f64>,
    pub target: Option<f64>,
    pub lowest_seen: Option<f64>,
    pub highest_seen: Option<f64>,
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
}

impl Heater {
    pub fn is_on(&self) -> bool {
        self.target > 0.0
    }

    pub(super) fn is_one(object: &str) -> bool {
        object == objects::HEATER_BED
            || names::is_extruder(object)
            || names::kind(object) == HEATER_GENERIC
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let heater: objects::Heater = status.read(object)?;
        let settings: HeaterSettings = status.setting(object).unwrap_or_default();
        let extruder = names::is_extruder(object).then(|| {
            let can_extrude = status
                .read::<objects::Extruder>(object)
                .is_some_and(|extruder| extruder.can_extrude);
            let limits: ExtruderSettings = status.setting(object).unwrap_or_default();

            ExtruderLimits {
                can_extrude,
                coldest: limits.min_extrude_temp,
                longest: limits.max_extrude_only_distance,
            }
        });

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            temperature: heater.temperature,
            target: heater.target,
            power: heater.power,
            lowest: settings.min_temp,
            highest: settings.max_temp,
            extruder,
        })
    }

    pub(super) fn reading(&self) -> Reading {
        Reading {
            temperature: Some(self.temperature),
            target: Some(self.target),
            output: Some(self.power),
        }
    }

    pub(super) fn rank(&self) -> (u8, &str) {
        let group = match self.object.as_str() {
            object if names::is_extruder(object) => 0,
            objects::HEATER_BED => 1,
            _ => 2,
        };

        (group, &self.object)
    }
}

impl Sensor {
    pub fn has_target(&self) -> bool {
        names::kind(&self.object) == TEMPERATURE_FAN
    }

    pub(super) fn is_one(object: &str, heaters: &Heaters) -> bool {
        !Heater::is_one(object)
            && (SENSOR_KINDS.contains(&names::kind(object))
                || heaters.available_sensors.iter().any(|name| name == object))
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let sensor: TemperatureSensor = status.read(object)?;
        let settings: HeaterSettings = status.setting(object).unwrap_or_default();

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            temperature: sensor.temperature,
            target: sensor.target,
            lowest_seen: sensor.measured_min_temp,
            highest_seen: sensor.measured_max_temp,
            lowest: settings.min_temp,
            highest: settings.max_temp,
        })
    }

    pub(super) fn reading(&self, output: Option<f64>) -> Reading {
        Reading {
            temperature: self.temperature,
            target: self.target,
            output,
        }
    }
}
