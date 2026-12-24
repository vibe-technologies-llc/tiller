use std::convert::Infallible;

use serde::Deserialize;
use tiller_protocol::{
    Call,
    calls::updates::{
        AskAboutRecovery, GetUpdateStatus, RecoverRepository, RecoveryPlan, RefreshUpdates,
        RollBackUpdate, UpdateClient, UpdateEverything, UpdateKlipper, UpdateMoonraker,
        UpdateStatus, UpdateSystem, Upgrade,
    },
};

use crate::{
    ApiError, App, Context, Registry, RegistryError, Route, UpdateError,
    params::NoParams,
    updates::{self, KLIPPER, SYSTEM, TILLER},
};

const DONE: &str = "ok";
const MOONRAKER: &str = "moonraker";

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct NamedOrAll {
    name: Option<String>,
}

#[derive(Deserialize)]
struct ToRecover {
    name: String,
    #[serde(default)]
    hard: bool,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let post = |path| Some(Route::post(path));

    registry.add(
        GetUpdateStatus::METHOD,
        Some(Route::get("/machine/update/status")),
        status,
    )?;
    registry.add(
        RefreshUpdates::METHOD,
        post("/machine/update/refresh"),
        refresh,
    )?;
    registry.add(UpdateEverything::METHOD, post("/machine/update/full"), full)?;

    for (method, path, name) in [
        (UpdateKlipper::METHOD, "/machine/update/klipper", KLIPPER),
        (UpdateMoonraker::METHOD, "/machine/update/moonraker", TILLER),
        (UpdateSystem::METHOD, "/machine/update/system", SYSTEM),
    ] {
        registry.add(method, post(path), move |context, _params: NoParams| {
            update(context, name.to_owned())
        })?;
    }

    registry.add(UpdateClient::METHOD, post("/machine/update/client"), client)?;
    registry.add(Upgrade::METHOD, post("/machine/update/upgrade"), upgrade)?;
    registry.add(
        RecoverRepository::METHOD,
        post("/machine/update/recover"),
        recover,
    )?;
    registry.add(
        RollBackUpdate::METHOD,
        post("/machine/update/rollback"),
        roll_back,
    )?;
    registry.add(
        AskAboutRecovery::METHOD,
        Some(Route::get("/tiller/updates/recovery")),
        recovery,
    )?;

    Ok(())
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = updates::follow_places(app) => never,
        never = updates::undo_what_is_owed(app) => never,
    }
}

async fn status(context: Context, _params: NoParams) -> Result<UpdateStatus, ApiError> {
    Ok(updates::status(&context.app).await)
}

async fn refresh(context: Context, wanted: NamedOrAll) -> Result<UpdateStatus, ApiError> {
    let name = wanted.name.map(as_we_call_it);

    updates::refresh(&context.app, name.as_deref()).await
}

async fn full(context: Context, _params: NoParams) -> Result<&'static str, ApiError> {
    updates::go_forward_with_all(&context.app).await?;

    Ok(DONE)
}

async fn client(context: Context, wanted: Named) -> Result<&'static str, ApiError> {
    update(context, wanted.name).await
}

async fn upgrade(context: Context, wanted: NamedOrAll) -> Result<&'static str, ApiError> {
    match wanted.name {
        Some(name) => update(context, name).await,
        None => full(context, NoParams {}).await,
    }
}

async fn update(context: Context, name: String) -> Result<&'static str, ApiError> {
    let name = as_we_call_it(name);

    refuse_what_is_no_repository(&name)?;
    updates::go_forward(&context.app, &name).await?;

    Ok(DONE)
}

async fn recover(context: Context, wanted: ToRecover) -> Result<&'static str, ApiError> {
    let name = as_we_call_it(wanted.name);

    refuse_what_is_no_repository(&name)?;
    updates::recover(&context.app, &name, wanted.hard).await?;

    Ok(DONE)
}

async fn roll_back(context: Context, wanted: Named) -> Result<&'static str, ApiError> {
    let name = as_we_call_it(wanted.name);

    refuse_what_is_no_repository(&name)?;
    updates::go_back(&context.app, &name).await?;

    Ok(DONE)
}

async fn recovery(context: Context, wanted: Named) -> Result<RecoveryPlan, ApiError> {
    updates::plan(&context.app, &wanted.name).await
}

fn as_we_call_it(name: String) -> String {
    if name == MOONRAKER {
        TILLER.to_owned()
    } else {
        name
    }
}

fn refuse_what_is_no_repository(name: &str) -> Result<(), UpdateError> {
    match name {
        SYSTEM => Err(UpdateError::PackagesNotPermitted),
        TILLER => Err(UpdateError::ComesAsAPackage),
        _ => Ok(()),
    }
}
