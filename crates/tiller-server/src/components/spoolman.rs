use serde_json::Value;
use tiller_protocol::{
    Call,
    calls::spoolman::{
        ActiveSpool, AskSpoolman, GetActiveSpool, GetSpoolmanStatus, SetActiveSpool, SpoolmanStatus,
    },
};

pub use crate::spoolman::run;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    params::NoParams,
    spoolman::{self, Spoolman},
};

const SPOOL: &str = "/server/spoolman/spool_id";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetSpoolmanStatus::METHOD,
        Some(Route::get("/server/spoolman/status")),
        status,
    )?;
    registry.add(
        GetActiveSpool::METHOD,
        Some(Route::get(SPOOL)),
        active_spool,
    )?;
    registry.add(SetActiveSpool::METHOD, Some(Route::post(SPOOL)), activate)?;
    registry.add(
        AskSpoolman::METHOD,
        Some(Route::post("/server/spoolman/proxy")),
        pass_on,
    )
}

fn configured(app: &App) -> Result<&Spoolman, ApiError> {
    app.spoolman().ok_or(ApiError::MethodNotFound)
}

async fn status(context: Context, _params: NoParams) -> Result<SpoolmanStatus, ApiError> {
    Ok(configured(&context.app)?.status())
}

async fn active_spool(context: Context, _params: NoParams) -> Result<ActiveSpool, ApiError> {
    Ok(ActiveSpool {
        spool_id: configured(&context.app)?.active(),
    })
}

async fn activate(context: Context, asked: SetActiveSpool) -> Result<ActiveSpool, ApiError> {
    let app = &context.app;

    spoolman::activate(app, configured(app)?, asked.spool_id).await
}

async fn pass_on(context: Context, asked: AskSpoolman) -> Result<Value, ApiError> {
    Ok(configured(&context.app)?.pass_on(asked).await?)
}
