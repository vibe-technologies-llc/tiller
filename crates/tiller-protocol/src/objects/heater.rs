use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Heater {
    pub temperature: f64,
    pub target: f64,
    pub power: f64,
}

impl Heater {
    pub fn is_heating(self) -> bool {
        self.target > 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Extruder {
    pub temperature: f64,
    pub target: f64,
    pub power: f64,
    pub can_extrude: bool,
    pub pressure_advance: f64,
    pub smooth_time: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct TemperatureSensor {
    pub temperature: Option<f64>,
    pub target: Option<f64>,
    pub measured_min_temp: Option<f64>,
    pub measured_max_temp: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Heaters {
    pub available_heaters: Vec<String>,
    pub available_sensors: Vec<String>,
    pub available_monitors: Vec<String>,
}
