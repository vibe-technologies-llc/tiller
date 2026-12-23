use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::server::ClientKind;
use crate::Call;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListExtensions {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Extensions {
    pub agents: Vec<AgentInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AgentInfo {
    pub name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub kind: ClientKind,
    pub url: String,
}

impl Call for ListExtensions {
    const METHOD: &'static str = "server.extensions.list";

    type Reply = Extensions;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CallAgent {
    pub agent: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,
}

impl Call for CallAgent {
    const METHOD: &'static str = "server.extensions.request";

    type Reply = Value;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SendAgentEvent {
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AgentEvent {
    pub agent: String,
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl Call for SendAgentEvent {
    const METHOD: &'static str = "connection.send_event";

    type Reply = String;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RegisterRemoteMethod {
    pub method_name: String,
}

impl Call for RegisterRemoteMethod {
    const METHOD: &'static str = "connection.register_remote_method";

    type Reply = String;
}
