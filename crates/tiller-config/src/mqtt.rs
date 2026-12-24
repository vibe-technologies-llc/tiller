mod quality;
mod status_object;
mod topic;
mod written;

use std::{path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};

use self::written::WrittenMqtt;
pub use self::{quality::MqttQos, status_object::StatusObject, topic::MqttTopic};
use crate::DeviceSecret;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "WrittenMqtt", into = "WrittenMqtt")]
pub struct MqttSection {
    pub host: String,
    pub port: u16,
    pub encryption: Option<MqttEncryption>,
    pub client_id: Option<String>,
    pub login: Option<MqttLogin>,
    pub instance_name: Option<MqttTopic>,
    pub status_objects: Vec<StatusObject>,
    pub status_interval: Option<Duration>,
    pub publish_split_status: bool,
    pub default_qos: MqttQos,
    pub api_qos: MqttQos,
    pub api: Option<MqttApi>,
    pub home_assistant: Option<MqttTopic>,
    written: Box<WrittenMqtt>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MqttEncryption {
    pub certificate: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MqttLogin {
    pub user: String,
    pub password: Option<DeviceSecret>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MqttApi {
    pub user: Option<String>,
    pub methods: Option<Vec<String>>,
}

#[cfg(test)]
mod tests;
