use std::time::{Duration, UNIX_EPOCH};

use jiff::{Timestamp, tz::TimeZone};
use tiller_files::LogToRoll;
use tiller_machine::{MachineError, Service, ServiceAction};

use crate::{
    ApiError, App, components::machine::refuse_to_act_on, files::Pace, host::find_klippers_unit,
};

const STAMP_OF_A_ROLLED_LOG: &str = "%Y-%m-%d_%H-%M-%S";

pub async fn roll_over(app: &App) -> Result<(), ApiError> {
    let machine = app.host().machine();
    let _one_at_a_time = machine.turn_to_roll_klippers_log().await;

    find_klippers_unit(app).await?;

    let unit = machine
        .klippers_unit()
        .ok_or(ApiError::KlippersServiceUnknown)?;
    let service = machine.service(&unit).await?;
    let log = app
        .files()
        .klippers_log()
        .ok_or(ApiError::KlippersLogUnknown)?;
    let to_roll = app
        .files()
        .run(Pace::Quick, move |files| {
            files.find_klippers_log_to_roll(&log)
        })
        .await?;

    refuse_to_act_on(app, &service).await?;

    tracing::info!(service = service.name, "rolling klipper's log over");

    let stop = match machine.act(ServiceAction::Stop, &service).await {
        Err(
            refused @ (MachineError::NotPermitted { .. }
            | MachineError::Refused { .. }
            | MachineError::OwnService(_)),
        ) => return Err(refused.into()),

        asked => asked,
    };
    let rolled = match stop {
        Ok(()) => rename_once_stopped(app, &service, to_roll).await,
        Err(error) => Err(error.into()),
    };

    if let Err(why) = machine.act(ServiceAction::Start, &service).await {
        tracing::error!(%why, service = service.name, "klipper is stopped and was not started again");

        return Err(ApiError::KlipperNotStartedAgain { unit, why });
    }

    rolled
}

async fn rename_once_stopped(
    app: &App,
    service: &Service,
    to_roll: LogToRoll,
) -> Result<(), ApiError> {
    let longest = app.limits().klipper_stops_within;

    app.host()
        .machine()
        .wait_until_stopped(service, longest)
        .await?;

    let stamp = stamp_of(app);

    app.files()
        .run(Pace::Quick, move |_files| to_roll.roll_over(&stamp))
        .await
}

fn stamp_of(app: &App) -> String {
    let unix = Duration::try_from_secs_f64(app.host().now().unix).unwrap_or_default();

    Timestamp::try_from(UNIX_EPOCH + unix)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system())
        .strftime(STAMP_OF_A_ROLLED_LOG)
        .to_string()
}
