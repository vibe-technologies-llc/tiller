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
