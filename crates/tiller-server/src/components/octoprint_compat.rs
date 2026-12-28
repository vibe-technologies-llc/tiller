use std::time::SystemTime;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, RawQuery},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};
use tiller_firmware::Snapshot;
use tiller_protocol::{
    Call as _, KlippyState, StatusTree,
    calls::{
        printer::{CancelPrint, PausePrint, ResumePrint, RunGcode, StartPrint},
        webcams::{Rotation, Webcam},
    },
    objects::{EXTRUDER, HEATER_BED, HEATERS, Heaters, JobState, PRINT_STATS},
};

use crate::{
    ApiError, App, Visitor, app::MOONRAKER_VERSION, arguments::Arguments, caller::Caller,
    files::GCODES, params, webcams,
};

const METHOD: &str = "octoprint_compat";
const OCTOPRINT_VERSION: &str = "1.5.0";
const CHAMBER: &str = "chamber";
const USUAL_STREAM: &str = "/webcam/?action=stream";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Offline,
    Error,
    Operational,
    Printing,
    Paused,
}

impl State {
    fn of(snapshot: &Snapshot) -> Self {
        match snapshot.state {
            KlippyState::Disconnected | KlippyState::Startup => Self::Offline,
            KlippyState::Error | KlippyState::Shutdown => Self::Error,

            KlippyState::Ready => match job_in(&snapshot.status) {
                JobState::Standby | JobState::Complete => Self::Operational,
                JobState::Printing => Self::Printing,
                JobState::Paused => Self::Paused,
                JobState::Cancelled | JobState::Error => Self::Error,
            },
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::Error => "Error",
            Self::Operational => "Operational",
            Self::Printing => "Printing",
            Self::Paused => "Paused",
        }
    }

    fn flags(self) -> Value {
        let is_closed_or_in_error = matches!(self, Self::Offline | Self::Error);

        json!({
            "operational": !is_closed_or_in_error,
            "paused": self == Self::Paused,
            "printing": self == Self::Printing,
            "cancelling": false,
            "pausing": false,
            "error": self == Self::Error,
            "ready": self == Self::Operational,
            "closedOrError": is_closed_or_in_error,
        })
    }
}

#[derive(Deserialize)]
struct Commands {
    #[serde(default)]
    commands: Vec<String>,
}

#[derive(Deserialize)]
struct JobCommand {
    command: String,
    action: Option<String>,
}

#[derive(Clone, Copy)]
enum Steering {
    Pause,
    Resume,
    Toggle,
    Cancel,
}

impl Steering {
    fn of(JobCommand { command, action }: JobCommand) -> Result<Self, ApiError> {
        match (command.as_str(), action.as_deref()) {
            ("cancel", _) => Ok(Self::Cancel),
            ("pause", None | Some("toggle")) => Ok(Self::Toggle),
            ("pause", Some("pause")) => Ok(Self::Pause),
            ("pause", Some("resume")) => Ok(Self::Resume),
            ("pause", _) => Err(ApiError::UnsupportedCommand(action.unwrap_or_default())),
            _ => Err(ApiError::UnsupportedCommand(command)),
        }
    }

    fn method_in(self, state: State) -> &'static str {
        match (self, state) {
            (Self::Cancel, _) => CancelPrint::METHOD,
            (Self::Resume, _) | (Self::Toggle, State::Paused) => ResumePrint::METHOD,
            (Self::Pause | Self::Toggle, _) => PausePrint::METHOD,
        }
    }
}

#[derive(Deserialize)]
struct Selection {
    command: String,
    #[serde(default)]
    print: bool,
}

pub fn transfers() -> Router<App> {
    Router::new()
        .route("/api/version", get(version))
        .route("/api/server", get(server))
        .route("/api/login", post(login))
        .route("/api/currentuser", get(login))
        .route("/api/settings", get(settings))
        .route("/api/job", get(job).post(steer))
        .route("/api/printer", get(printer))
        .route("/api/printer/command", post(command))
        .route("/api/printerprofiles", get(printer_profiles))
        .route("/api/files/moonraker/{*path}", post(select))
}

fn job_in(status: &StatusTree) -> JobState {
    status
        .raw(PRINT_STATS)
        .and_then(|job| JobState::deserialize(&job["state"]).ok())
        .unwrap_or_default()
}

fn sensors_in(status: &StatusTree) -> Vec<String> {
    status
        .read::<Heaters>(HEATERS)
        .unwrap_or_default()
        .available_sensors
}

fn tool_heated_by(sensor: &str) -> Option<String> {
    if sensor == HEATER_BED {
        return Some("bed".to_owned());
    }

    let number = match sensor.strip_prefix(EXTRUDER)? {
        "" => 0,
        number => number.parse::<u32>().ok()?,
    };

    Some(format!("tool{number}"))
}

fn reading_of(status: &StatusTree, sensor: &str) -> Value {
    let told = |field| {
        status
            .raw(sensor)
            .and_then(|fields| fields[field].as_f64())
            .unwrap_or_default()
    };

    json!({
        "actual": (told("temperature") * 100.0).round() / 100.0,
        "offset": 0,
        "target": told("target"),
    })
}

fn temperatures_in(status: &StatusTree) -> Map<String, Value> {
    sensors_in(status)
        .iter()
        .filter_map(|sensor| Some((tool_heated_by(sensor)?, reading_of(status, sensor))))
        .collect()
}

fn asked<T: DeserializeOwned>(
    query: Option<String>,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<T, ApiError> {
    let arguments = Arguments::read(&query.unwrap_or_default(), headers, body)?;

    Ok(params::read(arguments.params)?)
}

async fn version(caller: Caller) -> Result<Json<Value>, ApiError> {
    caller.admitted(METHOD)?;

    Ok(Json(json!({
        "server": OCTOPRINT_VERSION,
        "api": "0.1",
        "text": format!("OctoPrint (Moonraker {MOONRAKER_VERSION})"),
    })))
}

async fn server(caller: Caller) -> Result<Json<Value>, ApiError> {
    let app = caller.admitted(METHOD)?;
    let is_ready = app
        .firmware()
        .read(|snapshot| snapshot.state == KlippyState::Ready);

    Ok(Json(json!({
        "server": OCTOPRINT_VERSION,
        "safemode": (!is_ready).then_some("settings"),
    })))
}

async fn login(caller: Caller) -> Result<Json<Value>, ApiError> {
    caller.admitted(METHOD)?;

    Ok(Json(json!({
        "_is_external_client": false,
        "_login_mechanism": "apikey",
        "name": "_api",
        "active": true,
        "user": true,
        "admin": true,
        "apikey": null,
        "permissions": [],
        "groups": ["admins", "users"],
    })))
}

fn camera_of(app: &App, webcams: Vec<Webcam>, visitor: &Visitor) -> Value {
    let shown = webcams
        .into_iter()
        .find(|webcam| webcam.enabled)
        .map(|webcam| webcams::seen_by(app, visitor, webcam, SystemTime::now()));
    let shown = shown.as_ref();

    let (turns_back, turns_over) = match shown.map(|webcam| webcam.rotation) {
        None | Some(Rotation::Upright) => (false, false),
        Some(Rotation::Clockwise) => (true, true),
        Some(Rotation::UpsideDown) => (false, true),
        Some(Rotation::CounterClockwise) => (true, false),
    };
    let is_mirrored = shown.is_some_and(|webcam| webcam.flip_horizontal);
    let is_flipped = shown.is_some_and(|webcam| webcam.flip_vertical);

    json!({
        "flipH": is_mirrored != turns_over,
        "flipV": is_flipped != turns_over,
        "rotate90": turns_back,
        "streamUrl": shown.map_or(USUAL_STREAM, |webcam| webcam.stream_url.as_str()),
        "webcamEnabled": shown.is_some(),
    })
}

async fn settings(caller: Caller) -> Result<Json<Value>, ApiError> {
    let app = caller.admitted(METHOD)?;
    let webcams = webcams::all(&app).await?;

    Ok(Json(json!({
        "plugins": {
            "UltimakerFormatPackage": {
                "align_inline_thumbnail": false,
                "inline_thumbnail": false,
                "inline_thumbnail_align_value": "left",
                "inline_thumbnail_scale_value": "50",
                "installed": true,
                "installed_version": "0.2.2",
                "scale_inline_thumbnail": false,
                "state_panel_thumbnail": true,
            },
        },
        "feature": {"sdSupport": false, "temperatureGraph": false},
        "webcam": camera_of(&app, webcams, &caller.visitor()),
    })))
}

async fn job(caller: Caller) -> Result<Json<Value>, ApiError> {
    let app = caller.admitted(METHOD)?;
    let state = app.firmware().read(State::of);

    Ok(Json(json!({
        "job": {
            "file": {"name": null},
            "estimatedPrintTime": null,
            "filament": {"length": null},
            "user": null,
        },
        "progress": {
            "completion": null,
            "filepos": null,
            "printTime": null,
            "printTimeLeft": null,
            "printTimeOrigin": null,
        },
        "state": state.text(),
    })))
}

async fn steer(
    caller: Caller,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    let app = caller.admitted(METHOD)?;

    let steering = Steering::of(asked(query, &headers, &body)?)?;
    let state = app.firmware().read(State::of);

    let method = steering.method_in(state);

    caller.admitted(method)?;

    if !matches!(state, State::Printing | State::Paused) {
        return Err(ApiError::NothingToSteer);
    }

    caller.into_context().call(method, Map::new()).await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn printer(caller: Caller) -> Result<Json<Value>, ApiError> {
    let app = caller.admitted(METHOD)?;
    let (state, temperatures) = app
        .firmware()
        .read(|snapshot| (State::of(snapshot), temperatures_in(&snapshot.status)));

    Ok(Json(json!({
        "temperature": temperatures,
        "state": {"text": state.text(), "flags": state.flags()},
    })))
}

async fn printer_profiles(caller: Caller) -> Result<Json<Value>, ApiError> {
    let app = caller.admitted(METHOD)?;
    let sensors = app.firmware().read(|snapshot| sensors_in(&snapshot.status));
    let has = |heater: &str| sensors.iter().any(|sensor| sensor == heater);
    let axis = |speed: f64| json!({"speed": speed, "inverted": false});

    Ok(Json(json!({
        "profiles": {
            "_default": {
                "id": "_default",
                "name": "Default",
                "color": "default",
                "model": "Default",
                "default": true,
                "current": true,
                "heatedBed": has(HEATER_BED),
                "heatedChamber": has(CHAMBER),
                "axes": {
                    "x": axis(6000.0),
                    "y": axis(6000.0),
                    "z": axis(6000.0),
                    "e": axis(300.0),
                },
            },
        },
    })))
}

async fn command(
    caller: Caller,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    caller.admitted(RunGcode::METHOD)?;

    let Commands { commands } = asked(query, &headers, &body)?;
    let context = caller.into_context();

    let running = tokio::spawn(async move {
        for script in commands {
            let params = Map::from_iter([("script".to_owned(), Value::from(script))]);

            if context
                .clone()
                .call(RunGcode::METHOD, params)
                .await
                .is_err()
            {
                tracing::warn!("a command sent to /api/printer/command was refused");
            }
        }
    });

    running.await.map_err(|_| ApiError::HandlerPanicked)?;

    Ok(Json(json!({})))
}

async fn select(
    caller: Caller,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ApiError> {
    caller.admitted(StartPrint::METHOD)?;

    let Selection { command, print } = asked(query, &headers, &body)?;

    if command != "select" {
        return Err(ApiError::UnsupportedCommand(command));
    }

    if print {
        let file = path
            .strip_prefix(GCODES)
            .and_then(|below| below.strip_prefix('/'))
            .ok_or(ApiError::NotInGcodes)?;

        if caller.into_context().start_printing(file).await.is_err() {
            return Err(ApiError::PrintNotStarted);
        }
    }

    Ok(StatusCode::NO_CONTENT)
}
