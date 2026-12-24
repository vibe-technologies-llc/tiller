use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Call;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct PublishToBroker {
    pub topic: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qos: Option<u8>,
    #[serde(default)]
    pub retain: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PublishedToBroker {
    pub topic: String,
}

impl Call for PublishToBroker {
    const METHOD: &'static str = "server.mqtt.publish";

    type Reply = PublishedToBroker;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct HearFromBroker {
    pub topic: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qos: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct HeardFromBroker {
    pub topic: String,
    pub payload: Value,
}

impl Call for HearFromBroker {
    const METHOD: &'static str = "server.mqtt.subscribe";

    type Reply = HeardFromBroker;
}
