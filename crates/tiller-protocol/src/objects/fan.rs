use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Fan {
    pub speed: f64,
    pub rpm: Option<f64>,
}
