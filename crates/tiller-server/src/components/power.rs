use std::{convert::Infallible, future::pending, ops::ControlFlow, sync::Arc, time::Duration};

use futures_util::future::join_all;
use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_klippy::Snapshot;
use tiller_protocol::{
    Call, KlippyState,
    calls::power::{
        GetPowerDevice, GetPowerStates, ListPowerDevices, PowerDevices, PowerState, PowerStates,
        SwitchAction, SwitchDevicesOff, SwitchDevicesOn, SwitchPowerDevice,
    },
};
use tokio::time::{Instant, sleep, timeout};

use crate::{
    ApiError, App, Context, PowerError, Registry, RegistryError, Route,
    params::NoParams,
    power::{self, Asker, Device, Switch, Wish},
    until::until,
};

const DEVICE: &str = "/machine/device_power/device";

#[derive(Deserialize)]
struct NamedDevice {
    device: String,
}

#[derive(Deserialize)]
struct Wanted {
    device: String,
    action: String,
}

type Named = Map<String, Value>;

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListPowerDevices::METHOD,
        Some(Route::get("/machine/device_power/devices")),
        list,
    )?;
    registry.add(GetPowerDevice::METHOD, Some(Route::get(DEVICE)), one)?;
    registry.add(
        SwitchPowerDevice::METHOD,
        Some(Route::post(DEVICE)),
        switch_one,
    )?;
    registry.add(
        GetPowerStates::METHOD,
        Some(Route::get("/machine/device_power/status")),
        states,
    )?;

    for (method, path, action) in [
        (
            SwitchDevicesOn::METHOD,
            "/machine/device_power/on",
            SwitchAction::On,
        ),
        (
            SwitchDevicesOff::METHOD,
            "/machine/device_power/off",
            SwitchAction::Off,
        ),
    ] {
        registry.add(
            method,
            Some(Route::post(path)),
            move |context, named: Named| switch_each(context, action, named),
        )?;
    }

    Ok(())
}

async fn list(context: Context, _params: NoParams) -> Result<PowerDevices, ApiError> {
    Ok(PowerDevices {
        devices: context.app.power().list(),
    })
}

async fn one(
    context: Context,
    NamedDevice { device }: NamedDevice,
) -> Result<PowerStates, ApiError> {
    let app = &context.app;
    let state = power::look(app, app.power().find(&device)?).await;

    Ok(PowerStates::from([(device, state)]))
}

async fn switch_one(context: Context, wanted: Wanted) -> Result<PowerStates, ApiError> {
    let app = &context.app;
    let device = app.power().find(&wanted.device)?;

    let action = match wanted.action.to_lowercase().as_str() {
        "on" => SwitchAction::On,
        "off" => SwitchAction::Off,
        "toggle" => SwitchAction::Toggle,
        other => return Err(PowerError::UnknownAction(other.to_owned()).into()),
    };
    let state = power::switch(app, device, action).await?;

    Ok(PowerStates::from([(wanted.device, state)]))
}

async fn states(context: Context, named: Named) -> Result<PowerStates, ApiError> {
    of_each(&context.app, None, named).await
}

async fn switch_each(
    context: Context,
    action: SwitchAction,
    named: Named,
) -> Result<PowerStates, ApiError> {
    of_each(&context.app, Some(action), named).await
}

async fn of_each(
    app: &App,
    action: Option<SwitchAction>,
    named: Named,
) -> Result<PowerStates, ApiError> {
    if named.is_empty() {
        return Err(PowerError::NothingNamed.into());
    }

    let states = named
        .into_iter()
        .map(|(name, _)| state_of(app, action, name));

    join_all(states).await.into_iter().collect()
}

async fn state_of(
    app: &App,
    action: Option<SwitchAction>,
    name: String,
) -> Result<(String, PowerState), ApiError> {
    let state = match (app.power().find(&name), action) {
        (Err(_), _) => PowerState::DeviceNotFound,
        (Ok(device), None) => power::look(app, device).await,
        (Ok(device), Some(action)) => power::switch(app, device, action).await?,
    };

    Ok((name, state))
}

pub async fn run(app: &App) -> Infallible {
    let tended = app.power().devices().iter().map(|device| tend(app, device));

    tokio::select! {
        never = power::restart_klipper_when_powered(app) => never,
        _ = join_all(tended) => pending().await,
    }
}

async fn tend(app: &App, device: &Arc<Device>) -> Infallible {
    tokio::select! {
        never = follow_klipper(app, device), if device.is_klippers() => never,
        never = poll(app, device), if !device.is_klippers() => never,
        never = take_up_wishes(app, device) => never,
        never = switch_off_in_time(app, device) => never,
        never = switch_off_after_a_shutdown(app, device) => never,
    }
}

async fn poll(app: &App, device: &Arc<Device>) -> Infallible {
    if device.section().initial_state.is_some() {
        wait_until_klipper_is_met(app).await;
    }

    let give_up_at = Instant::now() + app.limits().initial_power_within;
    let mut is_new_to_us = true;

    loop {
        let state = power::look_in_turn(app, device).await;
        let does_answer = matches!(state, PowerState::On | PowerState::Off);

        if is_new_to_us && does_answer {
            is_new_to_us = false;

            if Instant::now() < give_up_at {
                power::give_its_initial_state(app, device).await;
            }
        }

        sleep(if does_answer {
            device.section().poll_interval
        } else {
            app.limits().power_asked_again_after
        })
        .await;
    }
}

async fn follow_klipper(app: &App, device: &Arc<Device>) -> Infallible {
    let mut snapshots = app.klippy().watch();
    let mut was_ready = false;

    loop {
        let shown = shown_by(device, &snapshots.borrow_and_update());
        let state = power::look_in_turn(app, device).await;
        let is_ready = matches!(state, PowerState::On | PowerState::Off);

        if is_ready && !was_ready {
            power::give_its_initial_state(app, device).await;
        }

        was_ready = is_ready;

        let shows_another = snapshots.wait_for(|snapshot| shown_by(device, snapshot) != shown);
        let look_at = (!is_ready).then(|| Instant::now() + app.limits().power_asked_again_after);

        let has_ended = tokio::select! {
            changed = shows_another => changed.is_err(),
            () = until(look_at) => false,
        };

        if has_ended {
            pending::<()>().await;
        }
    }
}

fn shown_by(device: &Device, snapshot: &Snapshot) -> Option<Result<Switch, String>> {
    device
        .shown_by(snapshot)
        .map(|shown| shown.map_err(|trouble| trouble.to_string()))
}

async fn wait_until_klipper_is_met(app: &App) {
    let mut snapshots = app.klippy().watch();

    let met = snapshots.wait_for(|snapshot| snapshot.state != KlippyState::Disconnected);

    if timeout(app.limits().klipper_met_within, met).await.is_err() {
        tracing::debug!("klipper is not there yet");
    }
}

async fn take_up_wishes(app: &App, device: &Arc<Device>) -> Infallible {
    loop {
        let wish = device.wishes().next().await;

        if let ControlFlow::Break(why) = take_up(app, device, wish).await {
            tracing::warn!(device = device.name(), asker = ?wish.asker, why, "not switched");
            app.tell_console(format!("!! {} is not switched: {why}", device.name()));
        }
    }
}

async fn take_up(app: &App, device: &Arc<Device>, wish: Wish) -> ControlFlow<String> {
    if wish.is_too_late(Instant::now()) {
        return ControlFlow::Break("it was asked for too long ago".to_owned());
    }

    match (power::switch(app, device, wish.action).await, wish.asker) {
        (Ok(_), _) | (Err(ApiError::PrintIsOn(_)), Asker::QueuedJob) => ControlFlow::Continue(()),
        (Err(error), _) => ControlFlow::Break(error.to_string()),
    }
}

async fn switch_off_in_time(app: &App, device: &Arc<Device>) -> Infallible {
    let mut trouble = Trouble::default();

    loop {
        let due = device.off_due_at();

        tokio::select! {
            () = device.until_the_timer_changes() => continue,
            () = until(due) => {}
        }

        match power::switch(app, device, SwitchAction::Off).await {
            Ok(_) => {
                device.forget_the_timer(due);
                trouble = Trouble::default();
            }

            Err(error) => {
                let again_at = Instant::now() + app.limits().power_asked_again_after;

                trouble.tell(device, &error);
                device.put_the_timer_off(due, again_at);
            }
        }
    }
}

async fn switch_off_after_a_shutdown(app: &App, device: &Arc<Device>) -> Infallible {
    match device.section().off_when_shutdown_after {
        Some(delay) => switch_off_after_each_shutdown(app, device, delay).await,
        None => pending().await,
    }
}

async fn switch_off_after_each_shutdown(
    app: &App,
    device: &Arc<Device>,
    delay: Duration,
) -> Infallible {
    let mut snapshots = app.klippy().watch();

    let mut before = snapshots.borrow_and_update().state;

    loop {
        if snapshots.changed().await.is_err() {
            pending::<()>().await;
        }

        let state = snapshots.borrow_and_update().state;
        let was_running = matches!(before, KlippyState::Ready | KlippyState::Startup);

        before = state;

        if state != KlippyState::Shutdown || !was_running {
            continue;
        }

        let recovers = snapshots.wait_for(|snapshot| snapshot.state != KlippyState::Shutdown);

        tokio::select! {
            biased;

            recovered = recovers => {
                if let Ok(snapshot) = recovered {
                    before = snapshot.state;
                }
            }
            () = switch_off_after(app, device, delay) => {}
        }
    }
}

async fn switch_off_after(app: &App, device: &Arc<Device>, delay: Duration) {
    let mut trouble = Trouble::default();

    sleep(delay).await;
    tracing::info!(
        device = device.name(),
        "klipper shut down, so it is switched off"
    );

    while let Err(error) = power::switch(app, device, SwitchAction::Off).await {
        trouble.tell(device, &error);
        sleep(app.limits().power_asked_again_after).await;
    }
}

#[derive(Default)]
struct Trouble(Option<String>);

impl Trouble {
    fn tell(&mut self, device: &Device, error: &ApiError) {
        let why = error.to_string();

        if self.0.as_ref() != Some(&why) {
            tracing::warn!(
                device = device.name(),
                why,
                "it is not switched off and is tried again"
            );
            self.0 = Some(why);
        }
    }
}
