use std::{
    fmt::{self, Display, Formatter},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use super::{DeviceAddress, DeviceSecret, DeviceUrl};
use crate::{ConfigError, MqttQos, MqttTopic};

const USUAL_CHIP: &str = "gpiochip0";
const CHIP: &str = "gpiochip";
const LINE: &str = "gpio";
const INVERTED: char = '!';

#[derive(Clone, Debug, PartialEq)]
pub enum PowerKind {
    Gpio(GpioSection),
    Klipper(KlipperSection),
    Tasmota(TasmotaSection),
    Shelly(ShellySection),
    HomeAssistant(HomeAssistantSection),
    Http(HttpSection),
    Mqtt(MqttPowerSection),
}

#[derive(Clone, Debug, PartialEq)]
pub struct GpioSection {
    pub pin: GpioPin,
    pub on_for_at_most: Option<Duration>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KlipperSection {
    pub object: KlipperObject,
    pub on_for_at_most: Option<Duration>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TasmotaSection {
    pub address: DeviceAddress,
    pub is_encrypted: bool,
    pub login: Option<Login>,
    pub output: u8,
    pub off_seconds_later: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShellySection {
    pub address: DeviceAddress,
    pub is_encrypted: bool,
    pub login: Option<Login>,
    pub output: u8,
    pub off_seconds_later: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HomeAssistantSection {
    pub address: DeviceAddress,
    pub is_encrypted: bool,
    pub token: DeviceSecret,
    pub entity: String,
    pub domain: String,
    pub status_delay: Duration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HttpSection {
    pub on: DeviceUrl,
    pub off: DeviceUrl,
    pub status: DeviceUrl,
    pub switched_with: AskedWith,
    pub login: Option<Login>,
    pub status_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MqttPowerSection {
    pub qos: Option<MqttQos>,
    pub command_topic: MqttTopic,
    pub payload_on: String,
    pub payload_off: String,
    pub retain_command_state: bool,
    pub state_topic: MqttTopic,
    pub state_timeout: Duration,
    pub status_key: Option<String>,
    pub query: Option<MqttQuery>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MqttQuery {
    pub topic: MqttTopic,
    pub payload: String,
    pub after_command: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Login {
    pub user: String,
    pub password: DeviceSecret,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AskedWith {
    #[default]
    Get,
    Post,
    Put,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct GpioPin {
    pub chip: String,
    pub line: u32,
    pub is_inverted: bool,
}

impl GpioPin {
    fn read(written: &str) -> Option<Self> {
        let (is_inverted, name) = match written.strip_prefix(INVERTED) {
            Some(name) => (true, name.trim_start()),
            None => (false, written),
        };
        let (chip, line) = name.split_once('/').unwrap_or((USUAL_CHIP, name));

        number(chip.strip_prefix(CHIP)?)?;

        Some(Self {
            chip: chip.to_owned(),
            line: number(line.strip_prefix(LINE)?)?,
            is_inverted,
        })
    }
}

impl TryFrom<String> for GpioPin {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(written.trim()).ok_or(ConfigError::PowerPin { pin: written })
    }
}

impl From<GpioPin> for String {
    fn from(pin: GpioPin) -> Self {
        pin.to_string()
    }
}

impl Display for GpioPin {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if self.is_inverted {
            write!(formatter, "{INVERTED}")?;
        }

        write!(formatter, "{}/{LINE}{}", self.chip, self.line)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum KlipperObject {
    OutputPin(String),
    GcodeMacro(String),
}

impl KlipperObject {
    fn read(written: &str) -> Option<Self> {
        let mut words = written.split_whitespace();

        match (words.next()?, words.next()?, words.next()) {
            ("output_pin", name, None) if is_a_name(name, "_-.") => {
                Some(Self::OutputPin(name.to_owned()))
            }

            ("gcode_macro", name, None) if is_a_name(name, "_") => {
                Some(Self::GcodeMacro(name.to_owned()))
            }

            _ => None,
        }
    }
}

impl TryFrom<String> for KlipperObject {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(&written).ok_or(ConfigError::PowerObject { object: written })
    }
}

impl From<KlipperObject> for String {
    fn from(object: KlipperObject) -> Self {
        object.to_string()
    }
}

impl Display for KlipperObject {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutputPin(name) => write!(formatter, "output_pin {name}"),
            Self::GcodeMacro(name) => write!(formatter, "gcode_macro {name}"),
        }
    }
}

pub(super) fn is_a_name(name: &str, signs: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|sign| sign.is_ascii_alphanumeric() || signs.contains(sign))
}

fn number(digits: &str) -> Option<u32> {
    digits
        .bytes()
        .all(|digit| digit.is_ascii_digit())
        .then(|| digits.parse().ok())
        .flatten()
}
