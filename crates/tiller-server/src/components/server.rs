use serde::Deserialize;
use tiller_protocol::{
    Call, KlippyState,
    calls::server::{GetServerInfo, ServerInfo},
};

use crate::{ApiError, App, Registry, RegistryError, Route, Verb};

const API_VERSION: [u32; 3] = [1, 5, 0];

#[derive(Deserialize)]
struct NoParams {}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetServerInfo::METHOD,
        Some(Route {
            verb: Verb::Get,
            path: "/server/info",
        }),
        info,
    )
}

async fn info(_app: App, _params: NoParams) -> Result<ServerInfo, ApiError> {
    Ok(ServerInfo {
        klippy_connected: false,
        klippy_state: KlippyState::Disconnected,
        components: vec!["server".to_owned()],
        failed_components: Vec::new(),
        registered_directories: Vec::new(),
        warnings: Vec::new(),
        websocket_count: 0,
        moonraker_version: concat!("tiller-", env!("CARGO_PKG_VERSION")).to_owned(),
        api_version: API_VERSION.to_vec(),
        api_version_string: API_VERSION.map(|part| part.to_string()).join("."),
    })
}
