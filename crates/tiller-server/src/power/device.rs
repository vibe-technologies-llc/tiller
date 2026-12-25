use std::{
    fmt::{self, Debug, Formatter},
    future::pending,
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tiller_config::{PowerKind, PowerSection};
use tiller_firmware::{Firmware, Snapshot};
use tiller_protocol::{
    Notification,
    calls::power::{PowerDevice, PowerDeviceKind, PowerState},
};
use tokio::{sync::Notify, time::Instant};

use super::{
    DeviceTrouble, PowerError, Switch, Switched, home_assistant::HomeAssistant, is_over,
    klipper_pin::KlipperPin, over_http::Wire, over_mqtt::OverMqtt, pin::Pin, plain_http::PlainHttp,
    shelly::Shelly, tasmota::Tasmota, wishes::Wishes,
};
use crate::{App, Host, Limits, api_error::in_full, mqtt::Mqtt};

enum Driver {
    Pin(Pin),
    Klipper(KlipperPin),
    Tasmota(Tasmota),
    Shelly(Shelly),
    HomeAssistant(HomeAssistant),
    PlainHttp(PlainHttp),
    OverMqtt(OverMqtt),
}

#[derive(Debug)]
struct Standing {
    state: PowerState,
    trouble: Option<String>,
    is_shutdown: bool,
    off_due_at: Option<Instant>,
    off_by_itself_at: Option<Instant>,
    is_going_off: bool,
}

pub struct Device {
    name: String,
    section: PowerSection,
    driver: Driver,
    turn: tokio::sync::Mutex<()>,
    standing: Mutex<Standing>,
    timer_changed: Notify,
    wishes: Wishes,
}

impl Debug for Device {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Device({})", self.name)
    }
}

impl Device {
    pub fn new(
        name: &str,
        section: PowerSection,
        host: &Host,
        firmware: &dyn Firmware,
        mqtt: &Arc<Mqtt>,
        limits: &Limits,
    ) -> Self {
        let wire = Wire {
            way_out: host.way_out().clone(),
            within: limits.power_answer,
        };

        let driver = match section.kind.clone() {
            PowerKind::Gpio(gpio) => Driver::Pin(Pin::new(host.machine().clone(), gpio.pin)),

            PowerKind::Klipper(pin) => {
                Driver::Klipper(KlipperPin::new(firmware, pin.object, limits.power_answer))
            }

            PowerKind::Tasmota(section) => Driver::Tasmota(Tasmota::new(wire, section)),
            PowerKind::Shelly(section) => Driver::Shelly(Shelly::new(wire, section)),

            PowerKind::HomeAssistant(section) => {
                Driver::HomeAssistant(HomeAssistant::new(wire, section))
            }

            PowerKind::Http(section) => Driver::PlainHttp(PlainHttp::new(wire, section)),

            PowerKind::Mqtt(section) => {
                Driver::OverMqtt(OverMqtt::new(mqtt, section, limits.power_answer))
            }
        };

        Self {
            name: name.to_owned(),
            section,
            driver,
            turn: tokio::sync::Mutex::default(),
            standing: Mutex::new(Standing {
                state: PowerState::Init,
                trouble: None,
                is_shutdown: false,
                off_due_at: None,
                off_by_itself_at: None,
                is_going_off: false,
            }),
            timer_changed: Notify::new(),
            wishes: Wishes::default(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn section(&self) -> &PowerSection {
        &self.section
    }

    pub fn state(&self) -> PowerState {
        self.standing.lock().state
    }

    pub fn told(&self) -> PowerDevice {
        self.told_as(&self.standing.lock())
    }

    pub fn is_klippers(&self) -> bool {
        matches!(self.driver, Driver::Klipper(_))
    }

    pub fn shown_by(&self, snapshot: &Snapshot) -> Option<Result<Switch, DeviceTrouble>> {
        match &self.driver {
            Driver::Klipper(pin) => Some(pin.shown_by(snapshot)),
            _ => None,
        }
    }

    pub async fn it_says_something(&self) {
        match &self.driver {
            Driver::OverMqtt(plug) => plug.something_changes().await,
            _ => pending().await,
        }
    }

    pub fn serves_the_printer(&self) -> bool {
        self.section.on_when_job_queued || self.section.restart_klipper_after.is_some()
    }

    pub fn is_going_off(&self) -> bool {
        let standing = self.standing.lock();
        let goes_off_by_itself = standing
            .off_by_itself_at
            .is_some_and(|moment| moment > Instant::now());

        standing.is_going_off || goes_off_by_itself
    }

    pub fn wishes(&self) -> &Wishes {
        &self.wishes
    }

    pub async fn until_the_timer_changes(&self) {
        self.timer_changed.notified().await;
    }

    pub fn off_due_at(&self) -> Option<Instant> {
        self.standing.lock().off_due_at
    }

    pub fn put_the_timer_off(&self, due: Option<Instant>, until: Instant) {
        self.change_the_timer(due, Some(until));
    }

    pub fn forget_the_timer(&self, due: Option<Instant>) {
        self.change_the_timer(due, None);
    }

    fn change_the_timer(&self, known: Option<Instant>, to: Option<Instant>) {
        let mut standing = self.standing.lock();

        if standing.off_due_at == known {
            standing.off_due_at = to;
        }
    }

    fn longest_on(&self) -> Option<Duration> {
        match &self.section.kind {
            PowerKind::Gpio(gpio) => gpio.on_for_at_most,
            PowerKind::Klipper(pin) => pin.on_for_at_most,
            _ => None,
        }
    }

    pub(super) fn turn(&self) -> &tokio::sync::Mutex<()> {
        &self.turn
    }

    pub(super) fn goes_off_if(&self, goes_off: bool) -> IsGoingOff<'_> {
        self.standing.lock().is_going_off = goes_off;

        IsGoingOff(self)
    }

    pub(super) async fn ask(&self, app: &App) -> Result<Switch, DeviceTrouble> {
        let found = match &self.driver {
            Driver::Pin(pin) => pin.look().await,
            Driver::Klipper(pin) => pin.look(app).await,
            Driver::Tasmota(plug) => plug.look().await,
            Driver::Shelly(plug) => plug.look().await,
            Driver::HomeAssistant(home) => home.look().await,
            Driver::PlainHttp(relay) => relay.look().await,
            Driver::OverMqtt(plug) => plug.look().await,
        }?;

        let mut standing = self.standing.lock();

        if found == Switch::Off || is_over(standing.off_by_itself_at, Instant::now()) {
            standing.off_by_itself_at = None;
        }

        Ok(if standing.off_by_itself_at.is_some() {
            Switch::Off
        } else {
            found
        })
    }

    pub(super) async fn put(&self, app: &App, to: Switch) -> Result<Switched, DeviceTrouble> {
        let every = app.limits().power_followed_every;

        match &self.driver {
            Driver::Pin(pin) => pin.switch(to).await,
            Driver::Klipper(pin) => pin.switch(app, to).await,
            Driver::Tasmota(plug) => plug.switch(to).await,
            Driver::Shelly(plug) => plug.switch(to).await,
            Driver::HomeAssistant(home) => home.switch(to, every).await,
            Driver::PlainHttp(relay) => relay.switch(to, every).await,
            Driver::OverMqtt(plug) => plug.switch(to).await,
        }
    }

    pub(super) fn is_switched(&self, app: &App, to: Switch, switched: Switched) {
        {
            let mut standing = self.standing.lock();

            standing.off_due_at = None;
            standing.off_by_itself_at = match switched {
                Switched::Now => None,
                Switched::OffIn(delay) => Some(Instant::now() + delay),
            };
        }

        self.settle(app, Ok(to));
    }

    pub(super) fn fails(&self, app: &App, trouble: DeviceTrouble) -> PowerError {
        let told = PowerError::Trouble {
            device: self.name.clone(),
            trouble,
        };

        if let PowerError::Trouble { trouble, .. } = &told
            && !matches!(trouble, DeviceTrouble::KlipperBusy { .. })
        {
            self.settle_in_trouble(app, trouble);
        }

        told
    }

    pub(super) fn settle(&self, app: &App, found: Result<Switch, DeviceTrouble>) -> bool {
        let state = match found {
            Ok(Switch::On) => PowerState::On,
            Ok(Switch::Off) => PowerState::Off,

            Err(trouble) => {
                self.settle_in_trouble(app, &trouble);
                return false;
            }
        };

        let mut standing = self.standing.lock();

        if standing.trouble.take().is_some() {
            tracing::info!(device = self.name, "it answers again");
        }

        if state == PowerState::Off {
            standing.off_due_at = None;
        } else if standing.off_due_at.is_none()
            && let Some(longest) = self.longest_on()
        {
            standing.off_due_at = Some(Instant::now() + longest);
            self.timer_changed.notify_one();
        }

        self.enter(app, &mut standing, state, false)
    }

    fn settle_in_trouble(&self, app: &App, trouble: &DeviceTrouble) {
        let mut standing = self.standing.lock();
        let told = in_full(trouble);

        let state = if matches!(trouble, DeviceTrouble::KlipperNotReady) {
            PowerState::Init
        } else {
            if standing.trouble.as_ref() != Some(&told) {
                tracing::warn!(device = self.name, trouble = told, "a power device fails");
            }

            standing.trouble = Some(told);
            PowerState::Error
        };
        let is_shutdown = matches!(trouble, DeviceTrouble::KlipperShutDown);

        if self.is_klippers() {
            standing.off_due_at = None;
        }

        self.enter(app, &mut standing, state, is_shutdown);
    }

    fn enter(
        &self,
        app: &App,
        standing: &mut Standing,
        state: PowerState,
        is_shutdown: bool,
    ) -> bool {
        if standing.state == state && standing.is_shutdown == is_shutdown {
            return false;
        }

        standing.state = state;
        standing.is_shutdown = is_shutdown;
        app.notify(&Notification::PowerChanged {
            device: self.told_as(standing),
        });

        true
    }

    fn told_as(&self, standing: &Standing) -> PowerDevice {
        PowerDevice {
            device: self.name.clone(),
            status: standing.state,
            locked_while_printing: self.section.locked_while_printing,
            kind: match self.section.kind {
                PowerKind::Gpio(_) => PowerDeviceKind::Gpio,
                PowerKind::Klipper(_) => PowerDeviceKind::KlipperDevice,
                PowerKind::Tasmota(_) => PowerDeviceKind::Tasmota,
                PowerKind::Shelly(_) => PowerDeviceKind::Shelly,
                PowerKind::HomeAssistant(_) => PowerDeviceKind::HomeAssistant,
                PowerKind::Http(_) => PowerDeviceKind::Http,
                PowerKind::Mqtt(_) => PowerDeviceKind::Mqtt,
            },
            is_shutdown: self.is_klippers().then_some(standing.is_shutdown),
        }
    }
}

#[must_use = "it counts as going off until this is dropped"]
pub struct IsGoingOff<'a>(&'a Device);

impl Drop for IsGoingOff<'_> {
    fn drop(&mut self) {
        self.0.standing.lock().is_going_off = false;
    }
}
