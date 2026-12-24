pub mod before_a_print;
mod device;
mod digest;
mod error;
mod home_assistant;
mod klipper_pin;
mod over_http;
mod over_mqtt;
mod pin;
mod plain_http;
mod restart;
mod shelly;
mod tasmota;
mod wishes;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tiller_config::{InitialState, PowerSection};
use tiller_firmware::Firmware;
use tiller_machine::ServiceAction;
use tiller_protocol::{
    KlippyState,
    calls::power::{PowerDevice, PowerState, SwitchAction},
};
use tokio::{
    sync::watch,
    time::{Instant, sleep},
};

pub(crate) use self::over_http::{basic, origin_of};
use self::restart::Restart;
pub use self::{
    device::Device,
    error::{CalledOff, DeviceTrouble, PowerError},
    restart::run as restart_klipper_when_powered,
    wishes::{Asker, Wish},
};
use crate::{ApiError, App, Host, Limits, components, mqtt::Mqtt};

const LOOKS_UNTIL_IT_FOLLOWS: usize = 5;
const BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const LONGEST_BETWEEN_LOOKS: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
}

impl Switch {
    pub fn read(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "on" | "1" | "true" => Some(Self::On),
            "off" | "0" | "false" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn from_truth(is_on: bool) -> Self {
        if is_on { Self::On } else { Self::Off }
    }

    fn other(self) -> Self {
        Self::from_truth(self == Self::Off)
    }
}

impl Display for Switch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::On => "on",
            Self::Off => "off",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switched {
    Now,
    OffIn(Duration),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Meanwhile {
    interventions: u64,
    commands: u64,
}

pub struct Power {
    devices: Vec<Arc<Device>>,
    meanwhile: watch::Sender<Meanwhile>,
    waiting_print: Mutex<Option<String>>,
    restart: watch::Sender<Option<Restart>>,
}

impl Power {
    pub fn new(
        sections: &BTreeMap<String, PowerSection>,
        host: &Host,
        firmware: &dyn Firmware,
        mqtt: &Arc<Mqtt>,
        limits: &Limits,
    ) -> Self {
        Self {
            devices: sections
                .iter()
                .map(|(name, section)| {
                    Arc::new(Device::new(
                        name,
                        section.clone(),
                        host,
                        firmware,
                        mqtt,
                        limits,
                    ))
                })
                .collect(),
            meanwhile: watch::Sender::default(),
            waiting_print: Mutex::default(),
            restart: watch::Sender::default(),
        }
    }

    pub fn devices(&self) -> &[Arc<Device>] {
        &self.devices
    }

    pub fn list(&self) -> Vec<PowerDevice> {
        self.devices.iter().map(|device| device.told()).collect()
    }

    pub fn find(&self, name: &str) -> Result<&Arc<Device>, PowerError> {
        self.devices
            .iter()
            .find(|device| device.name() == name)
            .ok_or_else(|| PowerError::Unknown(name.to_owned()))
    }

    pub fn somebody_steps_in(&self) {
        self.meanwhile
            .send_modify(|meanwhile| meanwhile.interventions += 1);
    }

    pub fn somebody_sends_a_command(&self) {
        self.meanwhile
            .send_modify(|meanwhile| meanwhile.commands += 1);
    }

    pub fn a_job_is_queued(&self) {
        for device in self.on_for_a_job() {
            device.wishes().add(SwitchAction::On, Asker::QueuedJob);
        }
    }

    pub fn refuse_if_one_is_going_off(&self) -> Result<(), PowerError> {
        match self
            .devices
            .iter()
            .find(|device| device.is_going_off() && device.section().locked_while_printing)
        {
            Some(device) => Err(PowerError::IsGoingOff(device.name().to_owned())),
            None => Ok(()),
        }
    }

    fn on_for_a_job(&self) -> impl Iterator<Item = &Arc<Device>> {
        self.devices
            .iter()
            .filter(|device| device.section().on_when_job_queued)
    }

    fn meanwhile(&self) -> Meanwhile {
        *self.meanwhile.borrow()
    }
}

pub async fn look_in_turn(app: &App, device: &Device) -> PowerState {
    let _turn = device.turn().lock().await;

    look_now(app, device).await
}

pub async fn look(app: &App, device: &Device) -> PowerState {
    let Ok(_turn) = device.turn().try_lock() else {
        return device.state();
    };

    look_now(app, device).await
}

async fn look_now(app: &App, device: &Device) -> PowerState {
    let found = device.ask(app).await;

    take_in(app, device, found).await;

    device.state()
}

async fn take_in(app: &App, device: &Device, found: Result<Switch, DeviceTrouble>) {
    let state = found.as_ref().ok().copied();
    let is_news = device.settle(app, found);

    if let Some(state) = state
        && is_news
        && !device.section().restrict_action_processing
    {
        act_on_a_change(app, device, state).await;
    }
}

pub async fn switch(
    app: &App,
    device: &Arc<Device>,
    action: SwitchAction,
) -> Result<PowerState, ApiError> {
    let (app, device) = (app.clone(), Arc::clone(device));

    let whoever_asked_may_leave =
        tokio::spawn(async move { switch_whole(&app, &device, action).await });

    whoever_asked_may_leave
        .await
        .unwrap_or(Err(ApiError::HandlerPanicked))
}

async fn switch_whole(
    app: &App,
    device: &Device,
    action: SwitchAction,
) -> Result<PowerState, ApiError> {
    let _turn = device.turn().lock().await;

    let found = device.ask(app).await;
    let state = found.as_ref().ok().copied();

    let to = match (action, found) {
        (SwitchAction::On, _) => Switch::On,
        (SwitchAction::Off, _) => Switch::Off,
        (SwitchAction::Toggle, Ok(state)) => state.other(),
        (SwitchAction::Toggle, Err(trouble)) => return Err(device.fails(app, trouble).into()),
    };

    if let Some(state) = state {
        take_in(app, device, Ok(state)).await;
    }

    if state == Some(to) {
        return Ok(device.state());
    }

    let _is_going_off = device.goes_off_if(to == Switch::Off);

    refuse_unless_it_may_change(app, device).await?;

    if to == Switch::Off && device.serves_the_printer() {
        app.power().somebody_steps_in();
    }

    match device.put(app, to).await {
        Ok(switched) => device.is_switched(app, to, switched),
        Err(trouble) => return Err(device.fails(app, trouble).into()),
    }

    tracing::info!(device = device.name(), state = %to, "a power device was switched");
    act_on_a_change(app, device, to).await;

    Ok(device.state())
}

pub async fn give_its_initial_state(app: &App, device: &Arc<Device>) {
    let Some(initial) = device.section().initial_state else {
        return;
    };

    if let Err(error) = app.print().refuse_if_on().await {
        tracing::info!(device = device.name(), %error, "it stays as it is");
        return;
    }

    let to = match initial {
        InitialState::On => SwitchAction::On,
        InitialState::Off => SwitchAction::Off,
    };

    match switch(app, device, to).await {
        Ok(PowerState::On) => act_on_services(app, device, Switch::On).await,
        Ok(PowerState::Off) => act_on_services(app, device, Switch::Off).await,
        Ok(_) => {}
        Err(error) => tracing::warn!(device = device.name(), %error, "it has no initial state"),
    }
}

async fn refuse_unless_it_may_change(app: &App, device: &Device) -> Result<(), ApiError> {
    for service in &device.section().bound_services {
        components::refuse_to_act_on_service(app, service.as_str()).await?;
    }

    if device.section().locked_while_printing {
        app.print().refuse_if_on().await?;
    }

    Ok(())
}

async fn act_on_a_change(app: &App, device: &Device, state: Switch) {
    act_on_services(app, device, state).await;

    if let Some(delay) = device.section().restart_klipper_after
        && state == Switch::On
    {
        app.power().want_a_restart(
            device.name(),
            delay,
            app.limits().klipper_restarted_after_power_within,
        );
    }
}

async fn act_on_services(app: &App, device: &Device, state: Switch) {
    let action = match state {
        Switch::On => ServiceAction::Start,
        Switch::Off => ServiceAction::Stop,
    };

    for service in &device.section().bound_services {
        let service = service.as_str();

        if device.is_klippers() && components::runs_klipper(app, service).await {
            tracing::warn!(
                device = device.name(),
                service,
                "it cannot be bound to that"
            );
            continue;
        }

        if let Err(error) = components::act_on_service(app, action, service).await {
            tracing::warn!(device = device.name(), service, %action, %error, "not done");
        }
    }
}

async fn until_it_follows<F>(
    to: Switch,
    at_first: Duration,
    look: impl Fn() -> F,
) -> Result<Switched, DeviceTrouble>
where
    F: Future<Output = Result<Switch, DeviceTrouble>>,
{
    sleep(at_first).await;

    for _ in 0..LOOKS_UNTIL_IT_FOLLOWS {
        if look().await? == to {
            return Ok(Switched::Now);
        }

        sleep(at_first.clamp(BETWEEN_LOOKS, LONGEST_BETWEEN_LOOKS)).await;
    }

    Err(DeviceTrouble::DidNotFollow(to))
}

fn klippers_state(app: &App) -> KlippyState {
    app.firmware().read(|snapshot| snapshot.state)
}

fn is_over(moment: Option<Instant>, now: Instant) -> bool {
    moment.is_some_and(|moment| moment <= now)
}
