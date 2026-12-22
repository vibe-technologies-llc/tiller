use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct FilamentSensor {
    pub filament_detected: bool,
    pub enabled: bool,
}
