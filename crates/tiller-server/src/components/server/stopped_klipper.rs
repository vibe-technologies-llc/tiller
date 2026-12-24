use std::{convert::Infallible, future::pending};

use tiller_machine::{AfterTheRun, MachineError, Service, ServiceAction, ServiceRun};
use tiller_store::StoppedKlipper;
use tokio::time::{sleep, timeout};

use crate::{ApiError, App, api_error::in_full};

pub async fn remember(app: &App, service: &Service) -> Result<(), ApiError> {
    let ServiceRun { unit, run, boot } = app.host().machine().run_of(service).await?;

    app.store()
        .write(move |store| Ok(store.keep_stopped_klipper(&StoppedKlipper { unit, run, boot })?))
        .await
}

pub async fn forget(app: &App) {
    let forgotten = app
        .store()
        .write(|store| Ok(store.forget_stopped_klipper()?))
        .await;

    if let Err(error) = forgotten {
        tracing::warn!(%error, "that klipper was stopped by us is still in the store");
    }
}

pub async fn somebody_else_decided(app: &App, service: &Service) {
    if matches!(kept(app).await, Ok(Some(stopped)) if stopped.unit == service.name) {
        forget(app).await;
    }
}

pub async fn start_again_what_was_left(app: &App) -> Infallible {
    while let Err(error) = start_again_in_turn(app).await {
        if !may_pass(&error) {
            break;
        }

        sleep(app.limits().save_again_after).await;
    }

    pending().await
}

pub async fn start_again_before_the_end(app: &App) {
    app.connections().close();

    if timeout(
        app.limits().klipper_started_again_within,
        start_again_in_turn(app),
    )
    .await
    .is_err()
    {
        tracing::error!("ending before klipper's service was started again");
    }
}

async fn start_again_in_turn(app: &App) -> Result<(), ApiError> {
    let _turn = app.host().machine().turn_on_klippers_service().await;

    start_again(app).await.inspect_err(|error| {
        tracing::error!(
            error = in_full(error),
            "klipper's service was stopped to roll its log over and is not started again"
        );
    })
}

async fn start_again(app: &App) -> Result<(), ApiError> {
    let Some(StoppedKlipper { unit, run, boot }) = kept(app).await? else {
        return Ok(());
    };

    let machine = app.host().machine();

    match machine
        .what_followed(&ServiceRun { unit, run, boot })
        .await?
    {
        AfterTheRun::NothingSince(service) => {
            machine.act(ServiceAction::Start, &service).await?;
            tracing::info!(
                service = service.name,
                "klipper is started again, as rolling its log over was cut short"
            );
        }

        followed => tracing::info!(?followed, "klipper's service is left as it is"),
    }

    forget(app).await;

    Ok(())
}

async fn kept(app: &App) -> Result<Option<StoppedKlipper>, ApiError> {
    app.store().read(|store| Ok(store.stopped_klipper()?)).await
}

fn may_pass(error: &ApiError) -> bool {
    !matches!(
        error,
        ApiError::Machine(
            MachineError::NoServiceManager
                | MachineError::NotPermitted { .. }
                | MachineError::Refused { .. }
        )
    )
}
