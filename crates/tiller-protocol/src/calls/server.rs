use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Call, KlippyState};

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetServerInfo {}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ServerInfo {
    pub klippy_connected: bool,
    pub klippy_state: KlippyState,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub failed_components: Vec<String>,
    #[serde(default)]
    pub registered_directories: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub websocket_count: usize,
    pub moonraker_version: String,
    #[serde(default)]
    pub api_version: Vec<u32>,
    #[serde(default)]
    pub api_version_string: String,
}

impl Call for GetServerInfo {
    const METHOD: &'static str = "server.info";

    type Reply = ServerInfo;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Identify {
    pub client_name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub kind: ClientKind,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientKind {
    Web,
    Mobile,
    Desktop,
    Display,
    Bot,
    Agent,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Identified {
    pub connection_id: u64,
}

impl Call for Identify {
    const METHOD: &'static str = "server.connection.identify";

    type Reply = Identified;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetWebsocketId {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct WebsocketId {
    pub websocket_id: u64,
}

impl Call for GetWebsocketId {
    const METHOD: &'static str = "server.websocket.id";

    type Reply = WebsocketId;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetServerConfig {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct ServerConfig {
    pub config: Map<String, Value>,
    pub orig: BTreeMap<String, BTreeMap<String, String>>,
    pub files: Vec<ConfigFileSections>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ConfigFileSections {
    pub filename: String,
    pub sections: Vec<String>,
}

impl Call for GetServerConfig {
    const METHOD: &'static str = "server.config";

    type Reply = ServerConfig;
}
