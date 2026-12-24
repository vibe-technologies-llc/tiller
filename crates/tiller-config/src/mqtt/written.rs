use std::{path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};

use super::{MqttApi, MqttEncryption, MqttLogin, MqttQos, MqttSection, MqttTopic, StatusObject};
use crate::{ConfigError, DeviceAddress, DeviceSecret};

const USUAL_PORT: u16 = 1883;
const USUAL_PORT_WITH_TLS: u16 = 8883;
const USUAL_DISCOVERY_PREFIX: &str = "homeassistant";
const LONGEST_CLIENT_ID: usize = 128;
const LEAST_INTERVAL: f64 = 0.25;
const MOST_INTERVAL: f64 = 3600.0;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct WrittenMqtt {
    address: DeviceAddress,
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(default)]
    enable_tls: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    certificate: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<DeviceSecret>,

    #[serde(skip_serializing_if = "Option::is_none")]
    instance_name: Option<MqttTopic>,
    #[serde(default)]
    status_objects: Vec<StatusObject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_interval: Option<f64>,
    #[serde(default)]
    publish_split_status: bool,
    #[serde(default)]
    default_qos: MqttQos,

    #[serde(default)]
    enable_moonraker_api: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_qos: Option<MqttQos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_methods: Option<Vec<String>>,

    #[serde(default)]
    home_assistant: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    discovery_prefix: Option<MqttTopic>,
}

impl WrittenMqtt {
    fn port(&self) -> Result<u16, ConfigError> {
        let usual = if self.enable_tls {
            USUAL_PORT_WITH_TLS
        } else {
            USUAL_PORT
        };

        let port = self
            .port
            .or(self.address.port.map(Into::into))
            .unwrap_or(usual);

        Some(port)
            .filter(|port| *port != 0)
            .ok_or(ConfigError::MqttPort)
    }

    fn encryption(&self) -> Result<Option<MqttEncryption>, ConfigError> {
        if !self.enable_tls && self.certificate.is_some() {
            return Err(ConfigError::MqttCertificateWithoutTls);
        }

        if let Some(path) = &self.certificate
            && !path.is_absolute()
        {
            return Err(ConfigError::MqttCertificatePath { path: path.clone() });
        }

        Ok(self.enable_tls.then(|| MqttEncryption {
            certificate: self.certificate.clone(),
        }))
    }

    fn login(&self) -> Result<Option<MqttLogin>, ConfigError> {
        match (&self.username, &self.password) {
            (None, None) => Ok(None),
            (None, Some(_)) => Err(ConfigError::MqttPasswordAlone),
            (Some(user), password) => Ok(Some(MqttLogin {
                user: user.clone(),
                password: password.clone(),
            })),
        }
    }

    fn client_id(&self) -> Result<Option<String>, ConfigError> {
        let is_unfit = |id: &String| {
            id.is_empty() || id.len() > LONGEST_CLIENT_ID || id.contains(char::is_control)
        };

        match &self.client_id {
            Some(id) if is_unfit(id) => Err(ConfigError::MqttClientId { id: id.clone() }),
            id => Ok(id.clone()),
        }
    }

    fn status_interval(&self) -> Result<Option<Duration>, ConfigError> {
        let Some(seconds) = self.status_interval.filter(|seconds| *seconds != 0.0) else {
            return Ok(None);
        };

        if (LEAST_INTERVAL..=MOST_INTERVAL).contains(&seconds) {
            Ok(Some(Duration::from_secs_f64(seconds)))
        } else {
            Err(ConfigError::MqttStatusInterval {
                seconds,
                least: LEAST_INTERVAL,
                most: MOST_INTERVAL,
            })
        }
    }

    fn api(&self) -> Result<Option<MqttApi>, ConfigError> {
        if !self.enable_moonraker_api {
            return Ok(None);
        }

        if self.api_user.is_none() && self.api_methods.is_none() {
            return Err(ConfigError::MqttApiForAnybody);
        }

        Ok(Some(MqttApi {
            user: self.api_user.clone(),
            methods: self.api_methods.clone(),
        }))
    }

    fn discovery_prefix(&self) -> Result<Option<MqttTopic>, ConfigError> {
        if !self.home_assistant {
            return Ok(None);
        }

        match &self.discovery_prefix {
            Some(prefix) => Ok(Some(prefix.clone())),
            None => USUAL_DISCOVERY_PREFIX.to_owned().try_into().map(Some),
        }
    }
}

impl TryFrom<WrittenMqtt> for MqttSection {
    type Error = ConfigError;

    fn try_from(written: WrittenMqtt) -> Result<Self, Self::Error> {
        Ok(Self {
            host: written.address.host.clone(),
            port: written.port()?,
            encryption: written.encryption()?,
            client_id: written.client_id()?,
            login: written.login()?,
            instance_name: written.instance_name.clone(),
            status_objects: written.status_objects.clone(),
            status_interval: written.status_interval()?,
            publish_split_status: written.publish_split_status,
            default_qos: written.default_qos,
            api_qos: written.api_qos.unwrap_or(written.default_qos),
            api: written.api()?,
            home_assistant: written.discovery_prefix()?,
            written: Box::new(written),
        })
    }
}

impl From<MqttSection> for WrittenMqtt {
    fn from(section: MqttSection) -> Self {
        *section.written
    }
}
