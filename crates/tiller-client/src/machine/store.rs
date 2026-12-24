use std::{collections::BTreeMap, time::Duration};

use tiller_protocol::calls::{
    machine::{
        CanNode, ProcStatUpdate, ProcStats, SerialDevice, ServiceStates, SystemInfo, Throttled,
        UsbDevice, VideoDevices,
    },
    power::{PowerDevice, PowerStates},
};

use super::{
    load::{LoadHistory, Sample},
    part::Part,
    parting::{Farewell, Parting},
};
use crate::reply::Reply;

const SLACK_OF_A_CLOCK: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Reading {
    Server,
    System,
    Load,
    Usb,
    Serial,
    Video,
    Power,
}

#[derive(Debug)]
pub(super) struct AskedEndstops {
    pub at: Duration,
    pub states: BTreeMap<String, String>,
}

#[derive(Debug, Default)]
pub struct Computer {
    is_used: bool,
    server: Part<()>,
    system: Part<SystemInfo>,
    load: Part<()>,
    usb: Part<Vec<UsbDevice>>,
    serial: Part<Vec<SerialDevice>>,
    video: Part<VideoDevices>,
    power: Part<Vec<PowerDevice>>,
    history: LoadHistory,
    on_since: Option<Duration>,
    throttled: Throttled,
    endstops: Option<AskedEndstops>,
    boards: BTreeMap<String, Vec<CanNode>>,
    farewell: Option<Farewell>,
    revision: u64,
}

impl Computer {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn parting(&self) -> Option<Parting> {
        self.farewell.map(|farewell| farewell.parting)
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(super) fn system(&self) -> &Part<SystemInfo> {
        &self.system
    }

    pub(super) fn usb(&self) -> &Part<Vec<UsbDevice>> {
        &self.usb
    }

    pub(super) fn serial(&self) -> &Part<Vec<SerialDevice>> {
        &self.serial
    }

    pub(super) fn video(&self) -> &Part<VideoDevices> {
        &self.video
    }

    pub(super) fn power(&self) -> &Part<Vec<PowerDevice>> {
        &self.power
    }

    pub(super) fn history(&self) -> &LoadHistory {
        &self.history
    }

    pub(super) fn on_since(&self) -> Option<Duration> {
        self.on_since
    }

    pub(super) fn throttled(&self) -> &Throttled {
        &self.throttled
    }

    pub(super) fn endstops(&self) -> Option<&AskedEndstops> {
        self.endstops.as_ref()
    }

    pub(super) fn boards_on(&self, interface: &str) -> Option<&[CanNode]> {
        self.boards.get(interface).map(Vec::as_slice)
    }

    pub(crate) fn want(&mut self) {
        let was_used = std::mem::replace(&mut self.is_used, true);

        if was_used {
            self.everything_is_read_again();
        }
    }

    pub(crate) fn look_again(&mut self) {
        if self.is_used {
            self.server.is_read_again();
            self.system.is_read_again();
            self.power.is_read_again();
        }
    }

    pub(crate) fn look_for_devices_again(&mut self) {
        self.usb.is_read_again();
        self.serial.is_read_again();
        self.video.is_read_again();
        self.system.is_read_again();
    }

    pub(crate) fn try_again(&mut self) {
        self.everything_is_read_again();
        self.changed();
    }

    fn everything_is_read_again(&mut self) {
        self.look_again();
        self.look_for_devices_again();
        self.load.is_read_again();
    }

    pub(crate) fn lost(&mut self) {
        self.everything_is_read_again();

        if self.endstops.take().is_some() || !self.boards.is_empty() {
            self.boards.clear();
            self.changed();
        }
    }

    pub(crate) fn next_reading(&mut self, has_power: bool) -> Option<Reading> {
        if !has_power && self.power.is_due() {
            let is_new = self.power.is_not_served();

            self.changed_if(is_new);
        }

        let reading = if self.server.is_due() {
            self.server.is_asked();
            Reading::Server
        } else if self.system.is_due() {
            self.system.is_asked();
            Reading::System
        } else if self.power.is_due() {
            self.power.is_asked();
            Reading::Power
        } else if self.load.is_due() {
            self.load.is_asked();
            Reading::Load
        } else if self.usb.is_due() {
            self.usb.is_asked();
            Reading::Usb
        } else if self.serial.is_due() {
            self.serial.is_asked();
            Reading::Serial
        } else if self.video.is_due() {
            self.video.is_asked();
            Reading::Video
        } else {
            return None;
        };

        Some(reading)
    }

    pub(crate) fn took_the_system(&mut self, reply: Reply<SystemInfo>) {
        let is_new = self.system.took(reply);

        self.changed_if(is_new);
    }

    pub(crate) fn took_the_usb_devices(&mut self, reply: Reply<Vec<UsbDevice>>) {
        let is_new = self.usb.took(reply);

        self.changed_if(is_new);
    }

    pub(crate) fn took_the_serial_devices(&mut self, reply: Reply<Vec<SerialDevice>>) {
        let is_new = self.serial.took(reply);

        self.changed_if(is_new);
    }

    pub(crate) fn took_the_video_devices(&mut self, reply: Reply<VideoDevices>) {
        let is_new = self.video.took(reply);

        self.changed_if(is_new);
    }

    pub(crate) fn took_the_power_devices(&mut self, reply: Reply<Vec<PowerDevice>>) {
        let is_new = self.power.took(reply);

        self.changed_if(is_new);
    }

    pub(crate) fn took_the_load(&mut self, now: Duration, stats: ProcStats) {
        let uptime = Duration::try_from_secs_f64(stats.system_uptime)
            .ok()
            .filter(|uptime| !uptime.is_zero());
        let on_since = uptime.map(|uptime| now.saturating_sub(uptime));

        self.history.record(Sample::of_a_reply(now, &stats));

        if is_another_moment(self.on_since, on_since) {
            self.on_since = on_since;
            self.changed();
        }

        self.is_throttled(stats.throttled_state.unwrap_or_default());
    }

    pub(crate) fn heard_the_load(&mut self, now: Duration, stats: &ProcStatUpdate) {
        self.history.record(Sample::of_an_update(now, stats));
    }

    pub(crate) fn is_throttled(&mut self, throttled: Throttled) {
        let is_new = self.throttled != throttled;

        self.throttled = throttled;
        self.changed_if(is_new);
    }

    pub(crate) fn services_changed(&mut self, states: ServiceStates) {
        let Some(system) = self.system.told_mut() else {
            return;
        };

        let mut is_new = false;

        for (name, state) in states {
            if system.service_state.get(&name) != Some(&state) {
                system.service_state.insert(name, state);
                is_new = true;
            }
        }

        self.changed_if(is_new);
    }

    pub(crate) fn power_changed(&mut self, now: PowerDevice) {
        let Some(devices) = self.power.told_mut() else {
            return;
        };

        let known = devices.iter_mut().find(|known| known.device == now.device);
        let is_new = known.as_deref() != Some(&now);

        match known {
            Some(known) => *known = now,
            None => devices.push(now),
        }

        self.changed_if(is_new);
    }

    pub(crate) fn power_was_switched(&mut self, states: &PowerStates) {
        let mut is_new = false;

        for device in self.power.told_mut().into_iter().flatten() {
            if let Some(status) = states.get(&device.device)
                && device.status != *status
            {
                device.status = *status;
                is_new = true;
            }
        }

        self.changed_if(is_new);
    }

    pub(crate) fn endstops_were_asked(&mut self, now: Duration, states: BTreeMap<String, String>) {
        self.endstops = Some(AskedEndstops { at: now, states });
        self.changed();
    }

    pub(crate) fn forget_the_endstops(&mut self) {
        if self.endstops.take().is_some() {
            self.changed();
        }
    }

    pub(crate) fn boards_were_found(&mut self, interface: String, boards: Vec<CanNode>) {
        self.boards.insert(interface, boards);
        self.changed();
    }

    pub(crate) fn says_farewell(&mut self, parting: Parting, now: Duration) {
        self.farewell = Some(Farewell::said(parting, now));
        self.changed();
    }

    pub(crate) fn is_back(&mut self) {
        if self.farewell.take().is_some() {
            self.changed();
        }
    }

    pub(crate) fn is_still_there(&mut self, now: Duration) {
        if self
            .farewell
            .is_some_and(|farewell| farewell.came_to_nothing(now))
        {
            self.is_back();
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
    }

    fn changed_if(&mut self, is_new: bool) {
        if is_new {
            self.changed();
        }
    }
}

fn is_another_moment(known: Option<Duration>, told: Option<Duration>) -> bool {
    match (known, told) {
        (Some(known), Some(told)) => known.abs_diff(told) > SLACK_OF_A_CLOCK,
        (known, told) => known != told,
    }
}
