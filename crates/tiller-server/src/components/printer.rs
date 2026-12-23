mod jobs;
mod objects;
mod passed_through;

use std::time::SystemTime;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_klippy::KlippyError;
use tiller_protocol::{
    Call, KlippyState,
    calls::printer::{
        CancelPrint, EmergencyStop, GetGcodeHelp, GetPrinterInfo, ListObjects, PausePrint,
        QueryEndstops, QueryObjects, RestartFirmware, RestartKlipper, ResumePrint, RunGcode,
        StartPrint, SubscribeObjects,
    },
};

use crate::{ApiError, App, Context, Registry, RegistryError, Route, params::NoParams};

const DONE: &str = "ok";

#[derive(Deserialize)]
struct Script {
    script: String,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let get = Route::get;
    let post = Route::post;

    registry.add(GetPrinterInfo::METHOD, Some(get("/printer/info")), info)?;
    registry.add(
        ListObjects::METHOD,
        Some(get("/printer/objects/list")),
        objects::list,
    )?;
    registry.add(
        QueryObjects::METHOD,
        Some(get("/printer/objects/query")),
        objects::query,
    )?;
    registry.add(GetGcodeHelp::METHOD, Some(get("/printer/gcode/help")), help)?;
    registry.add(
        QueryEndstops::METHOD,
        Some(get("/printer/query_endstops/status")),
        endstops,
    )?;

    for (method, path) in [
        (GetPrinterInfo::METHOD, "/printer/info"),
        (ListObjects::METHOD, "/printer/objects/list"),
        (QueryObjects::METHOD, "/printer/objects/query"),
        (GetGcodeHelp::METHOD, "/printer/gcode/help"),
        (QueryEndstops::METHOD, "/printer/query_endstops/status"),
    ] {
        registry.serve_also_at(method, post(path))?;
    }

    registry.add(
        SubscribeObjects::METHOD,
        Some(post("/printer/objects/subscribe")),
        objects::subscribe,
    )?;
    registry.add(
        EmergencyStop::METHOD,
        Some(post("/printer/emergency_stop")),
        emergency_stop,
    )?;
    registry.add(
        RunGcode::METHOD,
        Some(post("/printer/gcode/script")),
        script,
    )?;
    registry.add(
        RestartKlipper::METHOD,
        Some(post("/printer/restart")),
        restart,
    )?;
    registry.add(
        RestartFirmware::METHOD,
        Some(post("/printer/firmware_restart")),
        firmware_restart,
    )?;
    registry.add(
        "printer.gcode.restart",
        Some(post("/printer/gcode/restart")),
        restart,
    )?;
    registry.add(
        "printer.gcode.firmware_restart",
        Some(post("/printer/gcode/firmware_restart")),
        firmware_restart,
    )?;
    registry.add(
        StartPrint::METHOD,
        Some(post("/printer/print/start")),
        jobs::start,
    )?;
    registry.add(
        PausePrint::METHOD,
        Some(post("/printer/print/pause")),
        jobs::pause,
    )?;
    registry.add(
        ResumePrint::METHOD,
        Some(post("/printer/print/resume")),
        jobs::resume,
    )?;
    registry.add(
        CancelPrint::METHOD,
        Some(post("/printer/print/cancel")),
        jobs::cancel,
    )?;
    registry.resolve_at_call_time(passed_through::resolve);

    Ok(())
}

async fn info(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "info", &Map::new()).await
}

async fn help(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "gcode/help", &Map::new()).await
}

async fn endstops(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "query_endstops/status", &Map::new()).await
}

async fn emergency_stop(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    Ok(or_done(context.app.klippy().emergency_stop().await?))
}

async fn script(context: Context, Script { script }: Script) -> Result<Value, ApiError> {
    run(&context, &script).await
}

async fn restart(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    leave(&context, "RESTART").await
}

async fn firmware_restart(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    leave(&context, "FIRMWARE_RESTART").await
}

async fn leave(context: &Context, command: &str) -> Result<Value, ApiError> {
    context.app.print().refuse_if_on()?;

    match run(context, command).await {
        Err(ApiError::Klippy(KlippyError::HungUp)) => Ok(json!(DONE)),
        outcome => outcome,
    }
}

fn keep_in_console(app: &App, script: &str) {
    let is_klipper_there = app
        .klippy()
        .read(|snapshot| snapshot.state != KlippyState::Disconnected);

    if is_klipper_there {
        app.data_store()
            .console
            .lock()
            .command(script, SystemTime::now());
    }
}

async fn run(context: &Context, script: &str) -> Result<Value, ApiError> {
    keep_in_console(&context.app, script);

    let params = Map::from_iter([("script".to_owned(), json!(script))]);

    ask(context, "gcode/script", &params).await
}

async fn ask(
    context: &Context,
    endpoint: &str,
    params: &Map<String, Value>,
) -> Result<Value, ApiError> {
    Ok(or_done(context.app.klippy().call(endpoint, params).await?))
}

fn or_done(answer: Value) -> Value {
    let is_nothing = match &answer {
        Value::Null | Value::Bool(false) => true,
        Value::Bool(true) => false,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
    };

    if is_nothing { json!(DONE) } else { answer }
}
