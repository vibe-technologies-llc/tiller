use std::{sync::Arc, time::Duration};

use futures_util::future::join_all;
use tiller_files::{FileVersion, RelativePath};
use tiller_protocol::{
    KlippyState,
    calls::power::{PowerState, SwitchAction},
};
use tokio::time::Instant;

use super::{CalledOff, Device, Meanwhile, Power, PowerError, klippers_state, look, switch};
use crate::{ApiError, App, files::Pace, until::until};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    WaitUntil(Instant),
    Go,
}

#[derive(Debug)]
struct Readiness {
    switched_at: Instant,
    rest: Duration,
    patience: Duration,
    was_ready: bool,
}

impl Readiness {
    fn look(
        &self,
        klipper: KlippyState,
        is_a_restart_to_come: bool,
        now: Instant,
    ) -> Result<Step, CalledOff> {
        let rested_at = self.switched_at + self.rest;
        let given_up_at = self.switched_at + self.patience;
        let is_rested = now >= rested_at;

        match klipper {
            KlippyState::Ready if is_rested => return Ok(Step::Go),
            KlippyState::Ready => return Ok(Step::WaitUntil(rested_at)),

            left if self.was_ready => return Err(CalledOff::KlipperLeft(left)),

            KlippyState::Shutdown | KlippyState::Error if is_rested && !is_a_restart_to_come => {
                return Err(CalledOff::NeedsARestart);
            }

            _ => {}
        }

        if now >= given_up_at {
            Err(CalledOff::NotReadyInTime(self.patience))
        } else if is_rested {
            Ok(Step::WaitUntil(given_up_at))
        } else {
            Ok(Step::WaitUntil(rested_at.min(given_up_at)))
        }
    }
}

#[derive(Debug, Default)]
pub struct Powered(Option<Beginning>);

#[derive(Debug)]
struct Beginning {
    file: String,
    switched_on: Vec<String>,
    meanwhile: Meanwhile,
}

impl Powered {
    pub fn refuse_if_something_happened(&self, app: &App) -> Result<(), ApiError> {
        let Some(beginning) = &self.0 else {
            return Ok(());
        };

        beginning
            .look(app)
            .inspect_err(|why| tell_why_not(app, &beginning.file, why))
            .map_err(|why| PowerError::from(why).into())
    }
}

impl Beginning {
    fn look(&self, app: &App) -> Result<(), CalledOff> {
        let power = app.power();

        let has_waited = !self.switched_on.is_empty();

        let now = power.meanwhile();
        let was_sent_a_command = has_waited && now.commands != self.meanwhile.commands;

        if was_sent_a_command || now.interventions != self.meanwhile.interventions {
            return Err(CalledOff::SomebodySteppedIn);
        }

        if !has_waited {
            return Ok(());
        }

        match klippers_state(app) {
            KlippyState::Ready => {}
            left => return Err(CalledOff::KlipperLeft(left)),
        }

        let is_off = |name: &&String| {
            power
                .find(name)
                .is_ok_and(|device| device.state() == PowerState::Off)
        };

        match self.switched_on.iter().find(is_off) {
            Some(name) => Err(CalledOff::WentOff(name.clone())),
            None => Ok(()),
        }
    }
}

struct Place<'a> {
    power: &'a Power,
}

impl<'a> Place<'a> {
    fn take(power: &'a Power, file: &RelativePath) -> Result<Self, PowerError> {
        let mut waiting = power.waiting_print.lock();

        if let Some(file) = waiting.clone() {
            return Err(PowerError::AnotherWaits { file });
        }

        *waiting = Some(file.to_string());

        Ok(Self { power })
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        *self.power.waiting_print.lock() = None;
    }
}

pub async fn switch_on_what_it_needs(app: &App, file: &RelativePath) -> Result<Powered, ApiError> {
    let power = app.power();
    let needed = power.on_for_a_job().collect::<Vec<_>>();

    if needed.is_empty() || app.print().current().is_some() {
        return Ok(Powered::default());
    }

    let _place = Place::take(power, file)?;
    let meanwhile = power.meanwhile();
    let at_once = Powered(Some(Beginning {
        file: file.to_string(),
        switched_on: Vec::new(),
        meanwhile,
    }));

    let states = join_all(needed.iter().map(|device| look(app, device))).await;
    let is_klipper_ready = klippers_state(app) == KlippyState::Ready;

    let missing = needed
        .iter()
        .zip(states)
        .filter(|(_, state)| *state != PowerState::On)
        .collect::<Vec<_>>();

    if missing.is_empty() {
        return Ok(at_once);
    }

    let silent = missing
        .iter()
        .filter(|(_, state)| *state != PowerState::Off)
        .map(|(device, _)| device.name())
        .collect::<Vec<_>>();

    if silent.len() == missing.len() && is_klipper_ready {
        app.tell_console(format!(
            "// {file} is printed, since Klipper is ready, though nobody knows whether {} is on",
            silent.join(", ")
        ));

        return Ok(at_once);
    }

    let missing = missing
        .into_iter()
        .map(|(device, _)| *device)
        .collect::<Vec<_>>();

    switch_on(app, file, &missing, meanwhile)
        .await
        .inspect_err(|error| tell_why_not(app, file, error))
}

async fn switch_on(
    app: &App,
    file: &RelativePath,
    missing: &[&Arc<Device>],
    meanwhile: Meanwhile,
) -> Result<Powered, ApiError> {
    let names = missing
        .iter()
        .map(|device| device.name().to_owned())
        .collect::<Vec<_>>();
    let version = version_of(app, file).await?;
    let was_ready = klippers_state(app) == KlippyState::Ready;

    app.tell_console(format!(
        "// {file} is printed once {} is on and Klipper is ready",
        names.join(", ")
    ));

    let (of_klippers, others): (Vec<_>, Vec<_>) =
        missing.iter().partition(|device| device.is_klippers());

    all_on(app, &others).await?;
    until_klipper_is_ready(app, meanwhile, was_ready).await?;
    all_on(app, &of_klippers).await?;

    if version_of(app, file).await? != version {
        return Err(PowerError::from(CalledOff::FileChanged).into());
    }

    Ok(Powered(Some(Beginning {
        file: file.to_string(),
        switched_on: names,
        meanwhile,
    })))
}

async fn all_on(app: &App, devices: &[&&Arc<Device>]) -> Result<(), ApiError> {
    join_all(
        devices
            .iter()
            .map(|device| switch(app, device, SwitchAction::On)),
    )
    .await
    .into_iter()
    .collect::<Result<Vec<_>, _>>()
    .map(|_| ())
}

async fn until_klipper_is_ready(
    app: &App,
    meanwhile: Meanwhile,
    was_ready: bool,
) -> Result<(), ApiError> {
    let power = app.power();
    let readiness = Readiness {
        switched_at: Instant::now(),
        rest: app.limits().rest_after_power_on,
        patience: app.limits().print_waits_for_power,
        was_ready,
    };

    let mut snapshots = app.firmware().watch();
    let mut happenings = power.meanwhile.subscribe();
    let mut restarts = power.restart.subscribe();

    loop {
        snapshots.mark_unchanged();
        restarts.mark_unchanged();

        if *happenings.borrow_and_update() != meanwhile {
            return Err(PowerError::from(CalledOff::SomebodySteppedIn).into());
        }

        let step = readiness
            .look(
                klippers_state(app),
                power.is_a_restart_to_come(),
                Instant::now(),
            )
            .map_err(PowerError::from)?;

        let Step::WaitUntil(moment) = step else {
            return Ok(());
        };

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = happenings.changed() => {}
            _ = restarts.changed() => {}
            () = until(Some(moment)) => {}
        }
    }
}

async fn version_of(app: &App, file: &RelativePath) -> Result<Option<FileVersion>, ApiError> {
    let file = file.clone();

    app.files()
        .run(Pace::Quick, move |files| files.gcode_version(&file))
        .await
}

fn tell_why_not(app: &App, file: &dyn std::fmt::Display, why: &dyn std::error::Error) {
    app.tell_console(format!("!! {file} is not printed: {why}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const REST: Duration = Duration::from_secs(2);
    const PATIENCE: Duration = Duration::from_mins(1);

    fn switched_at(now: Instant, was_ready: bool) -> Readiness {
        Readiness {
            switched_at: now,
            rest: REST,
            patience: PATIENCE,
            was_ready,
        }
    }

    #[tokio::test]
    async fn a_print_waits_until_klipper_is_ready_and_the_power_has_settled() {
        let now = Instant::now();
        let readiness = switched_at(now, false);
        let later = now + Duration::from_secs(20);

        assert_eq!(
            readiness.look(KlippyState::Ready, false, now),
            Ok(Step::WaitUntil(now + REST))
        );
        assert_eq!(
            readiness.look(KlippyState::Error, true, later),
            Ok(Step::WaitUntil(now + PATIENCE))
        );
        assert_eq!(
            readiness.look(KlippyState::Startup, false, later),
            Ok(Step::WaitUntil(now + PATIENCE))
        );
        assert_eq!(
            readiness.look(KlippyState::Ready, false, later),
            Ok(Step::Go)
        );
    }

    #[tokio::test]
    async fn a_print_does_not_wait_for_what_will_not_come() {
        let now = Instant::now();

        assert_eq!(
            switched_at(now, false).look(KlippyState::Error, false, now + REST),
            Err(CalledOff::NeedsARestart)
        );
        assert_eq!(
            switched_at(now, false).look(KlippyState::Disconnected, true, now + PATIENCE),
            Err(CalledOff::NotReadyInTime(PATIENCE))
        );
        assert_eq!(
            switched_at(now, true).look(KlippyState::Shutdown, true, now),
            Err(CalledOff::KlipperLeft(KlippyState::Shutdown))
        );
    }
}
