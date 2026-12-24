use std::time::Duration;

use hyper::StatusCode;
use thiserror::Error;
use tiller_firmware::FirmwareError;
use tiller_machine::MachineError;
use tiller_protocol::KlippyState;

use super::Switch;
use crate::{MqttError, WayOutError, api_error::in_full};

#[derive(Debug, Error)]
pub enum DeviceTrouble {
    #[error(transparent)]
    Unreached(#[from] WayOutError),
    #[error(transparent)]
    Broker(#[from] MqttError),
    #[error("it said nothing on `{topic}` within {} s", .within.as_secs_f64())]
    SilentOverMqtt { topic: String, within: Duration },
    #[error("it refused the login")]
    LoginRefused,
    #[error("it answered {0}")]
    Answered(StatusCode),
    #[error("its answer says neither on nor off")]
    Unreadable,
    #[error("Home Assistant says it is neither on nor off, so it cannot reach it")]
    UnknownToHomeAssistant,
    #[error("it was told to switch {0} and did not")]
    DidNotFollow(Switch),
    #[error(transparent)]
    Machine(#[from] MachineError),
    #[error("Klipper is not ready")]
    KlipperNotReady,
    #[error("Klipper is shut down")]
    KlipperShutDown,
    #[error("Klipper does not answer")]
    KlipperSilent,
    #[error("Klipper has no `{0}` that can be on or off")]
    MissingInKlipper(String),
    #[error("Klipper is busy. It switches {wanted} once Klipper gets to it, if ever")]
    KlipperBusy { wanted: Switch },
    #[error(transparent)]
    Klipper(#[from] FirmwareError),
}

#[derive(Debug, Error)]
pub enum PowerError {
    #[error("No valid device named {0}")]
    Unknown(String),
    #[error("Invalid requested action '{0}'")]
    UnknownAction(String),
    #[error("No arguments provided")]
    NothingNamed,
    #[error("power device {device}: {}", in_full(.trouble))]
    Trouble {
        device: String,
        #[source]
        trouble: DeviceTrouble,
    },
    #[error("{0} is just being switched off")]
    IsGoingOff(String),
    #[error("{file} waits for the power already")]
    AnotherWaits { file: String },
    #[error("{0}")]
    CalledOff(#[from] CalledOff),
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CalledOff {
    #[error("somebody stopped it, sent a command or switched a device meanwhile")]
    SomebodySteppedIn,
    #[error("Klipper {} meanwhile", left_for(*.0))]
    KlipperLeft(KlippyState),
    #[error("Klipper was not ready within {} s", .0.as_secs())]
    NotReadyInTime(Duration),
    #[error(
        "Klipper needs a restart now that the power is on. `restart_klipper_when_powered = true` \
         does that by itself"
    )]
    NeedsARestart,
    #[error("{0} is not on any more")]
    WentOff(String),
    #[error("the file was changed or deleted meanwhile")]
    FileChanged,
}

fn left_for(state: KlippyState) -> &'static str {
    match state {
        KlippyState::Shutdown => "shut down",
        KlippyState::Error => "met an error",
        KlippyState::Startup | KlippyState::Disconnected => "went away",
        KlippyState::Ready => "started again",
    }
}
