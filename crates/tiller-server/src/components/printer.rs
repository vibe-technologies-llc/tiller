mod jobs;
mod objects;
mod passed_through;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_klippy::KlippyError;
use tiller_protocol::{
    Call,
    calls::printer::{
        CancelPrint, EmergencyStop, GetGcodeHelp, GetPrinterInfo, ListObjects, PausePrint,
        QueryEndstops, QueryObjects, RestartFirmware, RestartKlipper, ResumePrint, RunGcode,
        SaveConfig, StartPrint, SubscribeObjects,
    },
};
use tokio::time::timeout;

use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    job_queue::{self, Halt},
    klipper::{DONE, ask, or_done, run},
    params::NoParams,
};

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
        SaveConfig::METHOD,
        Some(post("/tiller/printer/save_config")),
        save_config,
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
    ask(&context.app, "info", &Map::new()).await
}

async fn help(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context.app, "gcode/help", &Map::new()).await
}

async fn endstops(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context.app, "query_endstops/status", &Map::new()).await
}

async fn emergency_stop(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    let stop = context.app.klippy().emergency_stop();

    context.app.power().somebody_steps_in();
    job_queue::halt(&context.app, &Halt::EmergencyStop);

    Ok(or_done(stop.await?))
}

async fn script(context: Context, Script { script }: Script) -> Result<Value, ApiError> {
    context.app.power().somebody_sends_a_command();

    run(&context.app, &script).await
}

async fn restart(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    leave(&context, "RESTART").await
}

async fn firmware_restart(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    leave(&context, "FIRMWARE_RESTART").await
}

async fn save_config(context: Context, save: SaveConfig) -> Result<Value, ApiError> {
    context.app.print().refuse_if_on().await?;
    refuse_if_busy(&context.app).await?;

    leave(&context, save.script()).await
}

async fn refuse_if_busy(app: &App) -> Result<(), ApiError> {
    let nothing = Map::from_iter([("script".to_owned(), json!(""))]);
    let whatever_was_sent_before = ask(app, "gcode/script", &nothing);

    timeout(
        app.limits().klipper_gets_to_a_save,
        whatever_was_sent_before,
    )
    .await
    .map_err(|_| ApiError::KlipperBusy)?
    .map(|_| ())
}

async fn leave(context: &Context, command: &str) -> Result<Value, ApiError> {
    context.app.power().somebody_steps_in();
    context.app.print().refuse_if_on().await?;

    match run(&context.app, command).await {
        Err(ApiError::Klippy(KlippyError::HungUp)) => Ok(json!(DONE)),
        outcome => outcome,
    }
}
