use std::{path::Path, time::Duration};

use futures_util::future::try_join_all;
use thiserror::Error;
use tiller_machine::{MachineError, RunningKlipper};
use tokio::time::timeout;

use super::{memory::Told, what_tells_of_a_print};
use crate::{
    ApiError, App,
    api_error::in_full,
    runs_the_printer::{KlippyError, glance_at},
};

#[derive(Debug, Error)]
pub enum UnseenPrint {
    #[error("its command line names no API socket")]
    NoSocket,
    #[error("it does not answer")]
    Silent,
    #[error("{}", in_full(.0))]
    OutOfReach(#[source] KlippyError),
}

pub(crate) async fn klippers_beside_ours(app: &App) -> Result<Vec<RunningKlipper>, MachineError> {
    let machine = app.host().machine();
    let ours = machine.klippers_unit();
    let is_ours = |klipper: &RunningKlipper| match &ours {
        Some(unit) => klipper.unit == *unit,
        None => app
            .klipper()
            .is_some_and(|ours| klipper.socket.as_deref() == Some(ours.path())),
    };

    let running = machine.running_klippers().await?;

    Ok(running
        .into_iter()
        .filter(|klipper| !is_ours(klipper))
        .collect())
}

pub(crate) async fn refuse_if_one_prints(
    app: &App,
    klippers: &[RunningKlipper],
) -> Result<(), ApiError> {
    let longest_answer = app.limits().klipper_says_whether_it_prints;
    let asked = klippers
        .iter()
        .map(|klipper| refuse_if_it_prints(klipper, longest_answer));

    try_join_all(asked).await.map(drop)
}

async fn refuse_if_it_prints(
    klipper: &RunningKlipper,
    longest_answer: Duration,
) -> Result<(), ApiError> {
    let unit = || klipper.unit.clone();

    let told = ask(klipper.socket.as_deref(), longest_answer)
        .await
        .map_err(|why| ApiError::AnotherPrintMayBeOn { unit: unit(), why })?;

    match told.print() {
        Some(print) => Err(ApiError::AnotherPrintIsOn {
            unit: unit(),
            print,
        }),

        None => Ok(()),
    }
}

async fn ask(socket: Option<&Path>, longest_answer: Duration) -> Result<Told, UnseenPrint> {
    let socket = socket.ok_or(UnseenPrint::NoSocket)?;

    let seen = timeout(longest_answer, glance_at(socket, what_tells_of_a_print()))
        .await
        .map_err(|_| UnseenPrint::Silent)?
        .map_err(UnseenPrint::OutOfReach)?;

    Ok(Told::by(&seen))
}
