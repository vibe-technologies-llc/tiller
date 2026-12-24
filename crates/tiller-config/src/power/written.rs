use std::{
    fmt::{self, Display, Formatter},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use super::{
    AskedWith, DeviceAddress, DeviceSecret, DeviceUrl, GpioPin, GpioSection, HomeAssistantSection,
    HttpSection, InitialState, KlipperObject, KlipperSection, Login, MqttPowerSection, MqttQuery,
    PowerKind, PowerSection, ShellySection, TasmotaSection, kinds::is_a_name,
};
use crate::{ConfigError, MqttQos, MqttTopic, ServiceName};

const USUAL_USER: &str = "admin";
const USUAL_DOMAIN: &str = "switch";
const USUAL_PORT_OF_HOME_ASSISTANT: u16 = 8123;
const USUAL_OUTPUT_OF_TASMOTA: u8 = 1;
const USUAL_OUTPUT_OF_SHELLY: u8 = 0;
const LONGEST_DELAY_OF_TASMOTA: f64 = 360.0;
const LONGEST: f64 = 24.0 * 3600.0;
const SHORTEST_TIMER: f64 = 0.001;
const USUAL_POLL_INTERVAL: f64 = 30.0;
const USUAL_STATUS_DELAY: f64 = 1.0;
const USUAL_RESTART_DELAY: f64 = 1.0;
const USUAL_PAYLOAD_ON: &str = "on";
const USUAL_PAYLOAD_OFF: &str = "off";
const USUAL_STATE_TIMEOUT: f64 = 2.0;
const SERVICES_OF_KLIPPER: [&str; 2] = ["klipper", "klipper_mcu"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerType {
    Gpio,
    KlipperDevice,
    Tasmota,
    Shelly,
    #[serde(rename = "homeassistant")]
    HomeAssistant,
    Http,
    Mqtt,
}

impl Display for PowerType {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Gpio => "gpio",
            Self::KlipperDevice => "klipper_device",
            Self::Tasmota => "tasmota",
            Self::Shelly => "shelly",
            Self::HomeAssistant => "homeassistant",
            Self::Http => "http",
            Self::Mqtt => "mqtt",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Protocol {
    Http,
    Https,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct WrittenPower {
    #[serde(rename = "type")]
    kind: PowerType,
    #[serde(skip_serializing_if = "Option::is_none")]
    initial_state: Option<InitialState>,
    #[serde(default)]
    off_when_shutdown: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    off_when_shutdown_delay: Option<f64>,
    #[serde(default)]
    on_when_job_queued: bool,
    #[serde(default)]
    locked_while_printing: bool,
    #[serde(default)]
    restart_klipper_when_powered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    restart_delay: Option<f64>,
    #[serde(default)]
    bound_services: Vec<ServiceName>,
    #[serde(default = "yes")]
    restrict_action_processing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    poll_interval: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timer: Option<f64>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pin: Option<GpioPin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    object_name: Option<KlipperObject>,

    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<DeviceAddress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    protocol: Option<Protocol>,
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<DeviceSecret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_id: Option<u8>,

    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<DeviceSecret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_delay: Option<f64>,

    #[serde(skip_serializing_if = "Option::is_none")]
    on_url: Option<DeviceUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    off_url: Option<DeviceUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_url: Option<DeviceUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    method: Option<AskedWith>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_key: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    qos: Option<MqttQos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    command_topic: Option<MqttTopic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payload_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payload_off: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retain_command_state: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_topic: Option<MqttTopic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_timeout: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    query_topic: Option<MqttTopic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    query_payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    query_after_command: Option<bool>,
}

fn yes() -> bool {
    true
}

impl WrittenPower {
    fn needed<T: Clone>(&self, option: &'static str, value: Option<&T>) -> Result<T, ConfigError> {
        value.cloned().ok_or_else(|| self.missing(option))
    }

    fn missing(&self, option: &'static str) -> ConfigError {
        ConfigError::PowerOptionMissing {
            kind: self.kind,
            option,
        }
    }

    fn refuse_what_it_does_not_take(&self) -> Result<(), ConfigError> {
        use PowerType::{Gpio, HomeAssistant, Http, KlipperDevice, Mqtt, Shelly, Tasmota};

        let over_the_network: &[PowerType] = &[Tasmota, Shelly, HomeAssistant];
        let polled: &[PowerType] = &[Tasmota, Shelly, HomeAssistant, Http];
        let switched_from_outside: &[PowerType] =
            &[Gpio, Tasmota, Shelly, HomeAssistant, Http, Mqtt];
        let with_a_login: &[PowerType] = &[Tasmota, Shelly, Http];

        let options: [(&'static str, bool, &[PowerType]); 29] = [
            (
                "off_when_shutdown",
                self.off_when_shutdown,
                switched_from_outside,
            ),
            (
                "restart_klipper_when_powered",
                self.restart_klipper_when_powered,
                switched_from_outside,
            ),
            ("poll_interval", self.poll_interval.is_some(), polled),
            (
                "timer",
                self.timer.is_some(),
                &[Gpio, KlipperDevice, Tasmota, Shelly],
            ),
            ("pin", self.pin.is_some(), &[Gpio]),
            ("object_name", self.object_name.is_some(), &[KlipperDevice]),
            ("address", self.address.is_some(), over_the_network),
            ("protocol", self.protocol.is_some(), over_the_network),
            ("port", self.port.is_some(), &[HomeAssistant]),
            ("user", self.user.is_some(), with_a_login),
            ("password", self.password.is_some(), with_a_login),
            ("output_id", self.output_id.is_some(), &[Tasmota, Shelly]),
            ("token", self.token.is_some(), &[HomeAssistant]),
            ("device", self.device.is_some(), &[HomeAssistant]),
            ("domain", self.domain.is_some(), &[HomeAssistant]),
            (
                "status_delay",
                self.status_delay.is_some(),
                &[HomeAssistant],
            ),
            (
                "on_url, off_url and status_url",
                self.on_url.is_some() || self.off_url.is_some() || self.status_url.is_some(),
                &[Http],
            ),
            ("method", self.method.is_some(), &[Http]),
            ("status_key", self.status_key.is_some(), &[Http, Mqtt]),
            ("qos", self.qos.is_some(), &[Mqtt]),
            ("command_topic", self.command_topic.is_some(), &[Mqtt]),
            ("payload_on", self.payload_on.is_some(), &[Mqtt]),
            ("payload_off", self.payload_off.is_some(), &[Mqtt]),
            (
                "retain_command_state",
                self.retain_command_state.is_some(),
                &[Mqtt],
            ),
            ("state_topic", self.state_topic.is_some(), &[Mqtt]),
            ("state_timeout", self.state_timeout.is_some(), &[Mqtt]),
            ("query_topic", self.query_topic.is_some(), &[Mqtt]),
            ("query_payload", self.query_payload.is_some(), &[Mqtt]),
            (
                "query_after_command",
                self.query_after_command.is_some(),
                &[Mqtt],
            ),
        ];

        match options
            .into_iter()
            .find(|(_, is_written, takers)| *is_written && !takers.contains(&self.kind))
        {
            Some((option, ..)) => Err(ConfigError::PowerOptionUnfit {
                kind: self.kind,
                option,
            }),
            None => Ok(()),
        }
    }

    fn refuse_to_bind_klipper_to_itself(&self) -> Result<(), ConfigError> {
        let is_klippers = |service: &&ServiceName| SERVICES_OF_KLIPPER.contains(&service.as_str());

        match self.bound_services.iter().find(is_klippers) {
            Some(service) if self.kind == PowerType::KlipperDevice => {
                Err(ConfigError::PowerBoundToItself {
                    service: service.as_str().to_owned(),
                })
            }

            _ => Ok(()),
        }
    }

    fn login(&self) -> Option<Login> {
        self.password.clone().map(|password| Login {
            user: self.user.clone().unwrap_or_else(|| USUAL_USER.to_owned()),
            password,
        })
    }

    fn timer(&self) -> Result<Option<Duration>, ConfigError> {
        self.timer
            .map(|timer| seconds("timer", timer, SHORTEST_TIMER, LONGEST))
            .transpose()
    }

    fn whole_seconds_of_timer(&self, most: f64) -> Result<Option<u32>, ConfigError> {
        let whole = |timer: f64| {
            let until_off = seconds("timer", timer, 1.0, most)?;

            u32::try_from(until_off.as_secs())
                .ok()
                .filter(|_| until_off.subsec_nanos() == 0)
                .ok_or(ConfigError::PowerTimerNotWhole { timer })
        };

        self.timer.map(whole).transpose()
    }

    fn is_encrypted(&self) -> bool {
        self.protocol == Some(Protocol::Https)
    }

    fn read_kind(&self) -> Result<PowerKind, ConfigError> {
        Ok(match self.kind {
            PowerType::Gpio => PowerKind::Gpio(GpioSection {
                pin: self.needed("pin", self.pin.as_ref())?,
                on_for_at_most: self.timer()?,
            }),

            PowerType::KlipperDevice => PowerKind::Klipper(KlipperSection {
                object: self.needed("object_name", self.object_name.as_ref())?,
                on_for_at_most: self.timer()?,
            }),

            PowerType::Tasmota => PowerKind::Tasmota(TasmotaSection {
                address: self.needed("address", self.address.as_ref())?,
                is_encrypted: self.is_encrypted(),
                login: self.login(),
                output: self.output_id.unwrap_or(USUAL_OUTPUT_OF_TASMOTA),
                off_seconds_later: self.whole_seconds_of_timer(LONGEST_DELAY_OF_TASMOTA)?,
            }),

            PowerType::Shelly => PowerKind::Shelly(ShellySection {
                address: self.needed("address", self.address.as_ref())?,
                is_encrypted: self.is_encrypted(),
                login: self.login(),
                output: self.output_id.unwrap_or(USUAL_OUTPUT_OF_SHELLY),
                off_seconds_later: self.whole_seconds_of_timer(LONGEST)?,
            }),

            PowerType::HomeAssistant => PowerKind::HomeAssistant(self.read_home_assistant()?),

            PowerType::Http => PowerKind::Http(HttpSection {
                on: self.needed("on_url", self.on_url.as_ref())?,
                off: self.needed("off_url", self.off_url.as_ref())?,
                status: self.needed("status_url", self.status_url.as_ref())?,
                switched_with: self.method.unwrap_or_default(),
                login: self.login(),
                status_key: self.status_key.clone(),
            }),

            PowerType::Mqtt => PowerKind::Mqtt(self.read_mqtt()?),
        })
    }

    fn read_mqtt(&self) -> Result<MqttPowerSection, ConfigError> {
        let payload = |written: Option<&String>, usual: &str| {
            written.cloned().unwrap_or_else(|| usual.to_owned())
        };
        let payload_on = payload(self.payload_on.as_ref(), USUAL_PAYLOAD_ON);
        let payload_off = payload(self.payload_off.as_ref(), USUAL_PAYLOAD_OFF);

        if payload_on == payload_off {
            return Err(ConfigError::PowerPayloadsAlike);
        }

        if self.query_topic.is_none()
            && (self.query_payload.is_some() || self.query_after_command.is_some())
        {
            return Err(self.missing("query_topic"));
        }

        Ok(MqttPowerSection {
            qos: self.qos,
            command_topic: self.needed("command_topic", self.command_topic.as_ref())?,
            payload_on,
            payload_off,
            retain_command_state: self.retain_command_state.unwrap_or_default(),
            state_topic: self.needed("state_topic", self.state_topic.as_ref())?,
            state_timeout: seconds(
                "state_timeout",
                self.state_timeout.unwrap_or(USUAL_STATE_TIMEOUT),
                0.1,
                60.0,
            )?,
            status_key: self.status_key.clone(),
            query: self.query_topic.clone().map(|topic| MqttQuery {
                topic,
                payload: self.query_payload.clone().unwrap_or_default(),
                after_command: self.query_after_command.unwrap_or_default(),
            }),
        })
    }

    fn read_home_assistant(&self) -> Result<HomeAssistantSection, ConfigError> {
        let named = |option, name: String| {
            if is_a_name(&name, "_.") {
                Ok(name)
            } else {
                Err(ConfigError::PowerEntity { option, name })
            }
        };

        let mut address = self.needed("address", self.address.as_ref())?;

        let port = self
            .port
            .or(address.port.map(Into::into))
            .unwrap_or(USUAL_PORT_OF_HOME_ASSISTANT);

        address.port = Some(port.try_into().map_err(|_| ConfigError::PowerAddress)?);

        Ok(HomeAssistantSection {
            address,
            is_encrypted: self.is_encrypted(),
            token: self.needed("token", self.token.as_ref())?,
            entity: named("device", self.needed("device", self.device.as_ref())?)?,
            domain: named(
                "domain",
                self.domain
                    .clone()
                    .unwrap_or_else(|| USUAL_DOMAIN.to_owned()),
            )?,
            status_delay: seconds(
                "status_delay",
                self.status_delay.unwrap_or(USUAL_STATUS_DELAY),
                0.0,
                60.0,
            )?,
        })
    }
}

impl TryFrom<WrittenPower> for PowerSection {
    type Error = ConfigError;

    fn try_from(written: WrittenPower) -> Result<Self, Self::Error> {
        let kind = written.read_kind()?;

        written.refuse_what_it_does_not_take()?;
        written.refuse_to_bind_klipper_to_itself()?;

        let off_when_shutdown_after = seconds(
            "off_when_shutdown_delay",
            written.off_when_shutdown_delay.unwrap_or_default(),
            0.0,
            LONGEST,
        )?;
        let restart_klipper_after = seconds(
            "restart_delay",
            written.restart_delay.unwrap_or(USUAL_RESTART_DELAY),
            SHORTEST_TIMER,
            60.0,
        )?;

        Ok(Self {
            kind,
            initial_state: written.initial_state,
            off_when_shutdown_after: written.off_when_shutdown.then_some(off_when_shutdown_after),
            on_when_job_queued: written.on_when_job_queued,
            locked_while_printing: written.locked_while_printing,
            restart_klipper_after: written
                .restart_klipper_when_powered
                .then_some(restart_klipper_after),
            bound_services: written.bound_services.clone(),
            restrict_action_processing: written.restrict_action_processing,
            poll_interval: seconds(
                "poll_interval",
                written.poll_interval.unwrap_or(USUAL_POLL_INTERVAL),
                1.0,
                LONGEST,
            )?,
            written: Box::new(written),
        })
    }
}

impl From<PowerSection> for WrittenPower {
    fn from(section: PowerSection) -> Self {
        *section.written
    }
}

fn seconds(
    option: &'static str,
    seconds: f64,
    least: f64,
    most: f64,
) -> Result<Duration, ConfigError> {
    Duration::try_from_secs_f64(seconds)
        .ok()
        .filter(|_| (least..=most).contains(&seconds))
        .ok_or(ConfigError::PowerSeconds {
            option,
            seconds,
            least,
            most,
        })
}
