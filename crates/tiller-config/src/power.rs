mod address;
mod kinds;
mod secret;
mod switch;
mod written;

use std::time::Duration;

use serde::{Deserialize, Serialize};

use self::written::WrittenPower;
pub use self::{
    address::{DeviceAddress, DeviceUrl},
    kinds::{
        AskedWith, GpioPin, GpioSection, HomeAssistantSection, HttpSection, KlipperObject,
        KlipperSection, Login, MqttPowerSection, MqttQuery, PowerKind, ShellySection,
        TasmotaSection,
    },
    secret::DeviceSecret,
    switch::InitialState,
    written::PowerType,
};
use crate::ServiceName;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "WrittenPower", into = "WrittenPower")]
pub struct PowerSection {
    pub kind: PowerKind,
    pub initial_state: Option<InitialState>,
    pub off_when_shutdown_after: Option<Duration>,
    pub on_when_job_queued: bool,
    pub locked_while_printing: bool,
    pub restart_klipper_after: Option<Duration>,
    pub bound_services: Vec<ServiceName>,
    pub restrict_action_processing: bool,
    pub poll_interval: Duration,
    written: Box<WrittenPower>,
}

#[cfg(test)]
mod tests;
