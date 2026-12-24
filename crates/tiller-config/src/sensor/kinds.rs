use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use serde::{Deserialize, Serialize};

use super::{SensorFile, SensorUrl};
use crate::{DeviceSecret, Login, MqttQos, MqttTopic};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SensorType {
    Http,
    File,
    Mqtt,
}

impl Display for SensorType {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Http => "http",
            Self::File => "file",
            Self::Mqtt => "mqtt",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SensorKind {
    Http(HttpSensor),
    File(FileSensor),
    Mqtt(MqttSensor),
}

#[derive(Clone, Debug, PartialEq)]
pub struct HttpSensor {
    pub url: SensorUrl,
    pub credential: Option<SensorCredential>,
    pub paths: BTreeMap<String, Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileSensor {
    pub files: BTreeMap<String, SensorFile>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MqttSensor {
    pub topic: MqttTopic,
    pub qos: Option<MqttQos>,
    pub paths: BTreeMap<String, Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SensorCredential {
    Login(Login),
    Token(DeviceSecret),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SensorParameter {
    pub units: Option<String>,
    pub scale: f64,
}
