use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KlippyState {
    Ready,
    Startup,
    Shutdown,
    Error,
    #[default]
    #[serde(other)]
    Disconnected,
}

impl KlippyState {
    pub fn accepts_gcode(self) -> bool {
        self == Self::Ready
    }
}
