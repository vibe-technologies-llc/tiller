use serde::{Deserialize, Serialize, Serializer};
use tiller_protocol::Secret;

const HIDDEN: &str = "hidden";

#[derive(Clone, Debug, Deserialize)]
#[serde(transparent)]
pub struct DeviceSecret(Secret);

impl DeviceSecret {
    pub fn reveal(&self) -> &str {
        self.0.reveal()
    }
}

impl PartialEq for DeviceSecret {
    fn eq(&self, other: &Self) -> bool {
        self.reveal() == other.reveal()
    }
}

impl Serialize for DeviceSecret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(HIDDEN)
    }
}
