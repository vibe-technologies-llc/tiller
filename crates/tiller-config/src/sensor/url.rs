use serde::{Deserialize, Serialize};

use crate::{ConfigError, DeviceUrl};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SensorUrl(DeviceUrl);

impl SensorUrl {
    pub fn get(&self) -> &DeviceUrl {
        &self.0
    }
}

impl TryFrom<String> for SensorUrl {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        DeviceUrl::try_from(written)
            .map(Self)
            .map_err(|_| ConfigError::SensorUrl)
    }
}

impl From<SensorUrl> for String {
    fn from(url: SensorUrl) -> Self {
        url.0.to_string()
    }
}
