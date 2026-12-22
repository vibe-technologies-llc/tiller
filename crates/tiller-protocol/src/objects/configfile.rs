use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct HeaterSettings {
    pub min_temp: Option<f64>,
    pub max_temp: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ExtruderSettings {
    pub min_extrude_temp: Option<f64>,
    pub max_extrude_only_distance: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct MacroSettings {
    pub gcode: String,
    pub description: Option<String>,
    pub rename_existing: Option<String>,
}
