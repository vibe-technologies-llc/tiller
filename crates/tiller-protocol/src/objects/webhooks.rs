use serde::{Deserialize, Serialize};

use crate::KlippyState;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Webhooks {
    pub state: KlippyState,
    #[serde(default)]
    pub state_message: String,
}
