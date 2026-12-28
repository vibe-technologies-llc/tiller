use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Call, KlippyState, Secret, calls::files::ThumbnailInfo};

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
    pub missing_klippy_requirements: Vec<String>,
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
    pub access_token: Option<Secret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<Secret>,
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

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct RestartServer {}

impl Call for RestartServer {
    const METHOD: &'static str = "server.restart";

    type Reply = String;
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RollLogsOver {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct LogsRolledOver {
    pub rolled_over: Vec<String>,
    pub failed: BTreeMap<String, String>,
}

impl Call for RollLogsOver {
    const METHOD: &'static str = "server.logs.rollover";

    type Reply = LogsRolledOver;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetTemperatureStore {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_monitors: Option<bool>,
}

pub type TemperatureStore = BTreeMap<String, StoredSensor>;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct StoredSensor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperatures: Option<Vec<Option<f64>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<Option<f64>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub powers: Option<Vec<Option<f64>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speeds: Option<Vec<Option<f64>>>,
}

impl Call for GetTemperatureStore {
    const METHOD: &'static str = "server.temperature_store";

    type Reply = TemperatureStore;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetGcodeStore {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct GcodeStore {
    pub gcode_store: Vec<StoredGcode>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StoredGcode {
    pub message: String,
    pub time: f64,
    #[serde(rename = "type")]
    pub origin: GcodeOrigin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GcodeOrigin {
    Command,
    Response,
}

impl Call for GetGcodeStore {
    const METHOD: &'static str = "server.gcode_store";

    type Reply = GcodeStore;
}

#[derive(Clone, Debug, Serialize)]
pub struct GetFileMetadata {
    pub filename: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct FileMetadata {
    pub filename: String,
    pub size: Option<u64>,
    pub modified: Option<f64>,
    pub gcode_start_byte: Option<u64>,
    pub gcode_end_byte: Option<u64>,
    pub estimated_time: Option<f64>,
    pub object_height: Option<f64>,
    pub first_layer_height: Option<f64>,
    pub layer_height: Option<f64>,
    pub layer_count: Option<u32>,
    pub filament_total: Option<f64>,
    pub filament_weight_total: Option<f64>,
    pub thumbnails: Vec<ThumbnailInfo>,
}

impl Call for GetFileMetadata {
    const METHOD: &'static str = "server.files.metadata";

    type Reply = FileMetadata;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::ServerInfo;
    use crate::KlippyState;

    #[test]
    fn server_info_reads_missing_klippy_requirements_and_tolerates_an_older_moonraker_without_it() {
        let current: ServerInfo = serde_json::from_value(json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "moonraker_version": "v0.9.3",
            "missing_klippy_requirements": ["virtual_sdcard", "pause_resume"],
        }))
        .unwrap();
        let older: ServerInfo = serde_json::from_value(json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "moonraker_version": "v0.7.1",
        }))
        .unwrap();

        assert_eq!(current.klippy_state, KlippyState::Ready);
        assert_eq!(
            current.missing_klippy_requirements,
            ["virtual_sdcard", "pause_resume"]
        );
        assert_eq!(older.klippy_state, KlippyState::Ready);
        assert_eq!(older.missing_klippy_requirements, Vec::<String>::new());
    }
}
