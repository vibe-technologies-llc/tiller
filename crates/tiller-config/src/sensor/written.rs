use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use super::{
    FileSensor, HttpSensor, MqttSensor, SensorCredential, SensorFile, SensorKind, SensorParameter,
    SensorSection, SensorType, SensorUrl, history::WrittenHistoryField,
};
use crate::{
    ConfigError, DeviceSecret, Login, MqttQos, MqttTopic, StoreSize, TemperatureStoreSize,
};

const USUAL_POLL_INTERVAL: f64 = 10.0;
const LEAST_POLL_INTERVAL: f64 = 1.0;
const MOST_POLL_INTERVAL: f64 = 24.0 * 3600.0;
const USUAL_STORE_SIZE: usize = 1200;
const LONGEST_NAME: usize = 64;
pub(super) const LONGEST_UNITS: usize = 16;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WrittenSensor {
    #[serde(rename = "type")]
    kind: SensorType,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<SensorUrl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    password: Option<DeviceSecret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<DeviceSecret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_topic: Option<MqttTopic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    qos: Option<MqttQos>,
    #[serde(skip_serializing_if = "Option::is_none")]
    poll_interval: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sensor_store_size: Option<TemperatureStoreSize>,
    #[serde(default)]
    parameters: BTreeMap<String, WrittenParameter>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    history: BTreeMap<String, WrittenHistoryField>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WrittenParameter {
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<SensorFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    units: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
}

impl WrittenSensor {
    fn missing(&self, option: &'static str) -> ConfigError {
        ConfigError::SensorOptionMissing {
            kind: self.kind,
            option,
        }
    }

    fn refuse_what_it_does_not_take(&self) -> Result<(), ConfigError> {
        use SensorType::{File, Http, Mqtt};

        let in_a_parameter =
            |is_written: fn(&WrittenParameter) -> bool| self.parameters.values().any(is_written);

        let options: [(&'static str, bool, &[SensorType]); 9] = [
            ("url", self.url.is_some(), &[Http]),
            ("user", self.user.is_some(), &[Http]),
            ("password", self.password.is_some(), &[Http]),
            ("token", self.token.is_some(), &[Http]),
            ("state_topic", self.state_topic.is_some(), &[Mqtt]),
            ("qos", self.qos.is_some(), &[Mqtt]),
            ("poll_interval", self.poll_interval.is_some(), &[Http, File]),
            (
                "path",
                in_a_parameter(|parameter| parameter.path.is_some()),
                &[Http, Mqtt],
            ),
            (
                "file",
                in_a_parameter(|parameter| parameter.file.is_some()),
                &[File],
            ),
        ];

        match options
            .into_iter()
            .find(|(_, is_written, takers)| *is_written && !takers.contains(&self.kind))
        {
            Some((option, ..)) => Err(ConfigError::SensorOptionUnfit {
                kind: self.kind,
                option,
            }),
            None => Ok(()),
        }
    }

    fn credential(&self) -> Result<Option<SensorCredential>, ConfigError> {
        Ok(match (&self.token, &self.user, &self.password) {
            (None, None, None) => None,

            (Some(token), None, None) => Some(SensorCredential::Token(token.clone())),

            (None, Some(user), Some(password)) => Some(SensorCredential::Login(Login {
                user: user.clone(),
                password: password.clone(),
            })),

            _ => return Err(ConfigError::SensorCredential),
        })
    }

    fn paths(&self) -> BTreeMap<String, Option<String>> {
        self.parameters
            .iter()
            .map(|(name, parameter)| (name.clone(), parameter.path.clone()))
            .collect()
    }

    fn read_kind(&self) -> Result<SensorKind, ConfigError> {
        Ok(match self.kind {
            SensorType::Http => SensorKind::Http(HttpSensor {
                url: self.url.clone().ok_or_else(|| self.missing("url"))?,
                credential: self.credential()?,
                paths: self.paths(),
            }),

            SensorType::Mqtt => SensorKind::Mqtt(MqttSensor {
                topic: self
                    .state_topic
                    .clone()
                    .ok_or_else(|| self.missing("state_topic"))?,
                qos: self.qos,
                paths: self.paths(),
            }),

            SensorType::File => SensorKind::File(FileSensor {
                files: self
                    .parameters
                    .iter()
                    .map(|(name, parameter)| {
                        let file = parameter.file.clone();

                        Ok((name.clone(), file.ok_or_else(|| self.missing("file"))?))
                    })
                    .collect::<Result<_, ConfigError>>()?,
            }),
        })
    }

    fn read_parameters(&self) -> Result<BTreeMap<String, SensorParameter>, ConfigError> {
        if self.parameters.is_empty() {
            return Err(self.missing("parameters"));
        }

        self.parameters
            .iter()
            .map(|(name, parameter)| Ok((name.clone(), parameter.read(name)?)))
            .collect()
    }
}

impl WrittenParameter {
    fn read(&self, name: &str) -> Result<SensorParameter, ConfigError> {
        let scale = self.scale.unwrap_or(1.0);

        if !is_a_name(name) {
            return Err(ConfigError::SensorParameter {
                name: name.to_owned(),
            });
        }

        if !scale.is_finite() || scale == 0.0 {
            return Err(ConfigError::SensorScale { scale });
        }

        if let Some(units) = &self.units
            && !is_short_text(units, LONGEST_UNITS)
        {
            return Err(ConfigError::SensorUnits {
                units: units.clone(),
            });
        }

        Ok(SensorParameter {
            units: self.units.clone(),
            scale,
        })
    }
}

pub(super) fn is_a_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name
            .chars()
            .all(|sign| sign.is_ascii_alphanumeric() || "_-".contains(sign))
}

pub(super) fn is_short_text(text: &str, longest: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= longest && !text.contains(char::is_control)
}

impl TryFrom<WrittenSensor> for SensorSection {
    type Error = ConfigError;

    fn try_from(written: WrittenSensor) -> Result<Self, Self::Error> {
        let kind = written.read_kind()?;

        written.refuse_what_it_does_not_take()?;

        if let Some(name) = &written.name
            && !is_short_text(name, LONGEST_NAME)
        {
            return Err(ConfigError::SensorName { name: name.clone() });
        }

        let parameters = written.read_parameters()?;
        let history = written
            .history
            .iter()
            .map(|(name, field)| Ok((name.clone(), field.read(name, &parameters)?)))
            .collect::<Result<_, ConfigError>>()?;

        Ok(Self {
            kind,
            friendly_name: written.name.clone(),
            parameters,
            history,
            poll_interval: poll_interval(written.poll_interval.unwrap_or(USUAL_POLL_INTERVAL))?,
            store_size: written
                .sensor_store_size
                .unwrap_or(StoreSize::within_bounds(USUAL_STORE_SIZE)),
            written: Box::new(written),
        })
    }
}

impl From<SensorSection> for WrittenSensor {
    fn from(section: SensorSection) -> Self {
        *section.written
    }
}

fn poll_interval(seconds: f64) -> Result<Duration, ConfigError> {
    if (LEAST_POLL_INTERVAL..=MOST_POLL_INTERVAL).contains(&seconds) {
        Ok(Duration::from_secs_f64(seconds))
    } else {
        Err(ConfigError::SensorPollInterval {
            seconds,
            least: LEAST_POLL_INTERVAL,
            most: MOST_POLL_INTERVAL,
        })
    }
}
