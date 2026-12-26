use tiller_protocol::calls::power::{PowerDevice, PowerDeviceKind, PowerState};

use super::MachineDeed;
use crate::{Phase, Session, Tone, natural, printer::file_name, setup::in_a_row};

const KLIPPER_HAS_SHUT_DOWN: &str = "Klipper has shut down, and holds its pins until it is \
                                     restarted.";
pub(super) const NO_ANSWER: &str = "It does not answer. Is it plugged in and on the network? The server's log \
                         says more.";
const NOT_THERE: &str = "The server does not find it. Is its section in the configuration right?";

#[derive(Clone, Debug, PartialEq)]
pub struct PowerRow {
    pub name: String,
    pub about: String,
    pub is_on: Option<bool>,
    pub state: &'static str,
    pub tone: Tone,
    pub trouble: Option<&'static str>,
    pub afterwards: Option<String>,
}

impl PowerRow {
    pub const TITLE: &str = "Power devices";
    pub const SWITCHING: &str = "Being switched";

    pub fn all(session: &Session) -> Option<Vec<Self>> {
        let devices = session.computer().power().told()?;

        let mut rows: Vec<_> = devices
            .iter()
            .map(|device| Self::of(session, device))
            .collect();

        rows.sort_by(|one, other| natural::by_name(&one.name, &other.name));
        Some(rows)
    }

    pub fn switching(&self, is_on: bool) -> MachineDeed {
        MachineDeed::SwitchDevice {
            name: self.name.clone(),
            is_on,
        }
    }

    pub fn next(&self) -> Option<MachineDeed> {
        self.is_on.map(|is_on| self.switching(!is_on))
    }

    pub fn offered(&self) -> Vec<MachineDeed> {
        self.next().map_or_else(
            || [true, false].map(|is_on| self.switching(is_on)).into(),
            |next| vec![next],
        )
    }

    fn of(session: &Session, device: &PowerDevice) -> Self {
        let is_old = matches!(session.phase(), Phase::Offline | Phase::Refused);

        let (state, tone) = match device.status {
            PowerState::On => ("On", Tone::Good),
            PowerState::Off => ("Off", Tone::Quiet),
            PowerState::Init => ("Not asked yet", Tone::Quiet),
            PowerState::Error => ("Does not answer", Tone::Danger),
            PowerState::DeviceNotFound => ("Not found", Tone::Danger),
            PowerState::Unrecognised => ("Not known", Tone::Warning),
        };
        let lock = if device.locked_while_printing {
            ", locked during a print"
        } else {
            ""
        };

        Self {
            name: device.device.clone(),
            about: format!("{}{lock}", kind(device.kind)),
            is_on: match device.status {
                PowerState::On => Some(true),
                PowerState::Off => Some(false),
                _ => None,
            },
            state,
            tone: if is_old { Tone::Quiet } else { tone },
            trouble: match device.status {
                PowerState::Error => Some(NO_ANSWER),
                PowerState::DeviceNotFound => Some(NOT_THERE),
                _ if device.is_shutdown == Some(true) => Some(KLIPPER_HAS_SHUT_DOWN),
                _ => None,
            },
            afterwards: session
                .printer()
                .waiting_power()
                .devices
                .iter()
                .find(|waiting| waiting.device == device.device)
                .map(|waiting| format!("Goes off after {}", file_name(&waiting.filename))),
        }
    }
}

fn kind(kind: PowerDeviceKind) -> &'static str {
    match kind {
        PowerDeviceKind::Gpio => "Pin of the computer",
        PowerDeviceKind::KlipperDevice => "Pin of Klipper's",
        PowerDeviceKind::Tasmota => "Tasmota",
        PowerDeviceKind::Shelly => "Shelly",
        PowerDeviceKind::HomeAssistant => "Home Assistant",
        PowerDeviceKind::Http => "Switched by a web request",
        PowerDeviceKind::Mqtt => "Over MQTT",
        PowerDeviceKind::Unrecognised => "Device",
    }
}

pub(crate) fn off_after_this_print(names: &[String]) -> String {
    format!(
        "{} {} off after this print",
        in_a_row(names),
        if names.len() == 1 { "goes" } else { "go" }
    )
}
