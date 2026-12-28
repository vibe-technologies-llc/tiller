mod klippers_log;
pub(super) mod stopped_klipper;

use std::sync::Arc;

use serde::{
    Deserialize,
    de::{IntoDeserializer as _, value},
};
use serde_json::Map;
use tiller_config::ConfigFile;
use tiller_protocol::{
    Call, KlippyState, Secret,
    calls::server::{
        ClientKind, ConfigFileSections, GetServerConfig, GetServerInfo, GetWebsocketId, Identified,
        Identify, LogsRolledOver, RestartServer, RollLogsOver, ServerConfig, ServerInfo,
        WebsocketId,
    },
};

use crate::{
    ApiError, App, Client, Connection, Context, Moment, Purpose, Registry, RegistryError, Route,
    api_error::in_full, app::MOONRAKER_VERSION, params::NoParams, printer_cfg,
    restart::start_again, updates,
};

const COMPONENTS: [&str; 19] = [
    "announcements",
    "authorization",
    "data_store",
    "database",
    "extensions",
    "file_manager",
    "history",
    "job_queue",
    "klippy_apis",
    "klippy_connection",
    "machine",
    "notifier",
    "octoprint_compat",
    "proc_stats",
    "server",
    "tiller",
    "timelapse",
    "update_manager",
    "webcam",
];
const OUR_LOG: &str = "moonraker";
const KLIPPERS_LOG: &str = "klipper";
const DEVICES_THAT_SWITCH_POWER: &str = "power";
const SENSORS: &str = "sensor";
const BROKER: &str = "mqtt";
const TRACKER_OF_SPOOLS: &str = "spoolman";
const STRIPS_OF_WLED: &str = "wled";
const API_VERSION: [u32; 3] = [1, 5, 0];

#[derive(Deserialize)]
struct Introduction {
    client_name: String,
    version: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
    access_token: Option<Secret>,
    api_key: Option<Secret>,
}

#[derive(Deserialize)]
struct WhichLog {
    application: Option<String>,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetServerInfo::METHOD,
        Some(Route::get("/server/info")),
        info,
    )?;
    registry.add(
        GetServerConfig::METHOD,
        Some(Route::get("/server/config")),
        config,
    )?;
    registry.add(
        RestartServer::METHOD,
        Some(Route::post("/server/restart")),
        restart,
    )?;
    registry.add(
        RollLogsOver::METHOD,
        Some(Route::post("/server/logs/rollover")),
        roll_logs_over,
    )?;
    registry.add_for_connections(GetWebsocketId::METHOD, websocket_id)?;
    registry.add_for_connections(Identify::METHOD, identify)
}

fn warnings(app: &App, printer_cfg_warnings: Vec<String>) -> Vec<String> {
    let mut warnings = app.host().warnings();

    warnings.extend(app.files().warnings());
    warnings.extend(app.sensors().warnings());
    warnings.extend(app.mqtt().warnings(app));
    warnings.extend(printer_cfg_warnings);
    warnings.extend(updates::warnings(app));
    warnings
}

fn components(app: &App) -> Vec<String> {
    let power = (!app.power().devices().is_empty()).then_some(DEVICES_THAT_SWITCH_POWER);

    let mut components = COMPONENTS
        .into_iter()
        .chain(power)
        .chain((!app.sensors().is_empty()).then_some(SENSORS))
        .chain(app.mqtt().is_configured().then_some(BROKER))
        .chain(app.spoolman().map(|_| TRACKER_OF_SPOOLS))
        .chain((!app.lights().controllers().is_empty()).then_some(STRIPS_OF_WLED))
        .map(str::to_owned)
        .collect::<Vec<_>>();

    components.sort_unstable();
    components
}

async fn info(context: Context, _params: NoParams) -> Result<ServerInfo, ApiError> {
    let (klippy_state, missing) = context
        .app
        .firmware()
        .read(|snapshot| (snapshot.state, printer_cfg::missing_in(snapshot)));
    let lacked = printer_cfg::lacked(&context.app, missing);

    Ok(ServerInfo {
        klippy_connected: klippy_state != KlippyState::Disconnected,
        klippy_state,
        components: components(&context.app),
        failed_components: Vec::new(),
        registered_directories: context.app.files().root_names(),
        warnings: warnings(&context.app, lacked.warnings),
        websocket_count: context.app.connections().count(),
        moonraker_version: MOONRAKER_VERSION.to_owned(),
        missing_klippy_requirements: lacked.requirements,
        api_version: API_VERSION.to_vec(),
        api_version_string: API_VERSION.map(|part| part.to_string()).join("."),
    })
}

async fn config(context: Context, _params: NoParams) -> Result<ServerConfig, ApiError> {
    let file = context.app.config_file();

    let mut config = serde_json::to_value(&file.config)
        .and_then(serde_json::from_value::<Map<_, _>>)
        .map_err(ApiError::UnwritableReply)?;

    config.extend(context.app.sensors().sections_as_moonraker_names_them());

    Ok(ServerConfig {
        config,
        orig: file.written.clone(),
        files: sections_of(file).into_iter().collect(),
    })
}

fn sections_of(file: &ConfigFile) -> Option<ConfigFileSections> {
    if file.written.is_empty() {
        return None;
    }

    let filename = file.path.as_ref()?.file_name()?;

    Some(ConfigFileSections {
        filename: filename.to_string_lossy().into_owned(),
        sections: file.written.keys().cloned().collect(),
    })
}

async fn restart(context: Context, _params: NoParams) -> Result<&'static str, ApiError> {
    start_again(context).await?;

    Ok("ok")
}

async fn roll_logs_over(context: Context, which: WhichLog) -> Result<LogsRolledOver, ApiError> {
    let wanted = which.application.as_deref();

    if let Some(unknown) = wanted.filter(|named| ![OUR_LOG, KLIPPERS_LOG].contains(named)) {
        return Err(ApiError::LogUnknown(unknown.to_owned()));
    }

    let is_wanted = |name| wanted.is_none_or(|named| named == name);
    let mut reply = LogsRolledOver::default();

    if is_wanted(OUR_LOG) {
        reply
            .failed
            .insert(OUR_LOG.to_owned(), ApiError::NoLogFile.to_string());
    }

    if is_wanted(KLIPPERS_LOG) {
        match klippers_log::roll_over(&context.app).await {
            Ok(()) => reply.rolled_over.push(KLIPPERS_LOG.to_owned()),

            Err(error) => {
                tracing::warn!(error = in_full(&error), "klipper's log was not rolled over");
                reply
                    .failed
                    .insert(KLIPPERS_LOG.to_owned(), in_full(&error));
            }
        }
    }

    Ok(reply)
}

async fn websocket_id(
    _context: Context,
    connection: Arc<Connection>,
    _params: NoParams,
) -> Result<WebsocketId, ApiError> {
    Ok(WebsocketId {
        websocket_id: connection.id(),
    })
}

async fn identify(
    context: Context,
    connection: Arc<Connection>,
    introduction: Introduction,
) -> Result<Identified, ApiError> {
    let visitor = context.app.access().introduce(
        &connection.visitor(),
        introduction.access_token,
        introduction.api_key,
        Moment::now(),
    );

    context.app.access().admit(&visitor, Purpose::Identify)?;

    let client = Client {
        name: introduction.client_name,
        version: introduction.version,
        kind: kind_of_client(&introduction.kind)?,
        url: introduction.url,
    };

    tracing::info!(
        id = connection.id(),
        name = client.name,
        version = client.version,
        kind = ?client.kind,
        "a client introduced itself"
    );

    let is_agent = client.kind == ClientKind::Agent;

    connection.identify(client)?;
    context.app.connections().welcome(&connection, visitor)?;

    if is_agent {
        context
            .app
            .agents()
            .join(&context.app, &connection)
            .inspect_err(|_| connection.forget_introduction())?;
    }

    Ok(Identified {
        connection_id: connection.id(),
    })
}

fn kind_of_client(kind: &str) -> Result<ClientKind, ApiError> {
    let kind = kind.to_lowercase();

    ClientKind::deserialize(kind.as_str().into_deserializer())
        .map_err(|_: value::Error| ApiError::InvalidClientType(kind.clone()))
}
