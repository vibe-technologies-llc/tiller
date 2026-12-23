use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct OutputPin {
    #[serde(rename = "value")]
    pub fraction: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct LightStrip {
    pub color_data: Vec<[f64; 4]>,
}
