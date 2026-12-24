use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use toml::{Table, Value};

use crate::{Config, ConfigError, Overrides, PowerKind, SensorKind, Unreadable};

const POWER: &str = "power";
const SENSOR: &str = "sensor";
const MQTT: &str = "mqtt";
const LONGEST_NAME_OF_A_DEVICE: usize = 64;

pub type WrittenSections = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConfigFile {
    pub config: Config,
    pub path: Option<PathBuf>,
    pub written: WrittenSections,
    pub overrides: Overrides,
}

impl ConfigFile {
    pub fn load_under(path: &Path, overrides: Overrides) -> Result<Self, ConfigError> {
        let mut file = Self::load(path)?;

        overrides.clone().apply_to(&mut file.config);

        Ok(Self { overrides, ..file })
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,

            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    path: Some(path.to_owned()),
                    ..Self::default()
                });
            }

            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_owned(),
                    source,
                });
            }
        };

        Self::read(path, &text)
    }

    pub fn read(path: &Path, text: &str) -> Result<Self, ConfigError> {
        let unparsed = |source| ConfigError::Parse {
            path: path.to_owned(),
            source: Unreadable::within(text, source),
        };

        let config: Config = toml::from_str(text).map_err(unparsed)?;

        config.purge.refuse_what_the_macro_refuses()?;
        refuse_unfit_names_of_devices(&config)?;
        refuse_devices_without_their_broker(&config)?;
        refuse_unfit_repositories(&config)?;

        let mut sections: Table = toml::from_str(text).map_err(unparsed)?;

        hide_what_is_secret(&mut sections, &config).map_err(ConfigError::Unwritable)?;

        Ok(Self {
            config,
            path: Some(path.to_owned()),
            written: as_written(sections),
            overrides: Overrides::default(),
        })
    }
}

impl From<Config> for ConfigFile {
    fn from(config: Config) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }
}

fn refuse_unfit_names_of_devices(config: &Config) -> Result<(), ConfigError> {
    let is_unfit = |name: &&String| {
        name.trim().is_empty()
            || name.len() > LONGEST_NAME_OF_A_DEVICE
            || name.contains(char::is_control)
    };

    if let Some(name) = config.power.keys().find(is_unfit) {
        return Err(ConfigError::PowerName { name: name.clone() });
    }

    if let Some(name) = config.sensor.keys().find(is_unfit) {
        return Err(ConfigError::SensorName { name: name.clone() });
    }

    match config.wled.keys().find(is_unfit) {
        Some(name) => Err(ConfigError::WledName { name: name.clone() }),
        None => Ok(()),
    }
}

fn refuse_devices_without_their_broker(config: &Config) -> Result<(), ConfigError> {
    if config.mqtt.is_some() {
        return Ok(());
    }

    let power = config
        .power
        .iter()
        .find(|(_, device)| matches!(device.kind, PowerKind::Mqtt(_)))
        .map(|(name, _)| (POWER, name));
    let sensor = config
        .sensor
        .iter()
        .find(|(_, sensor)| matches!(sensor.kind, SensorKind::Mqtt(_)))
        .map(|(name, _)| (SENSOR, name));

    match power.or(sensor) {
        Some((section, name)) => Err(ConfigError::MqttMissing {
            section,
            name: name.clone(),
        }),
        None => Ok(()),
    }
}

fn refuse_unfit_repositories(config: &Config) -> Result<(), ConfigError> {
    config
        .repository
        .iter()
        .try_for_each(|(name, repository)| repository.refuse_what_cannot_be(name))
}

fn hide_what_is_secret(sections: &mut Table, config: &Config) -> Result<(), toml::ser::Error> {
    show_as_told(sections, POWER, Table::try_from(&config.power)?);
    show_as_told(sections, SENSOR, Table::try_from(&config.sensor)?);

    if let Some(mqtt) = &config.mqtt
        && let Some(options) = sections.get_mut(MQTT)
    {
        show_what_was_written(options, Table::try_from(mqtt)?);
    }

    Ok(())
}

fn show_as_told(sections: &mut Table, section: &str, mut shown: Table) {
    let Some(Value::Table(devices)) = sections.get_mut(section) else {
        return;
    };

    for (name, options) in devices {
        if let Some(Value::Table(told)) = shown.remove(name) {
            show_what_was_written(options, told);
        }
    }
}

fn show_what_was_written(options: &mut Value, mut told: Table) {
    let written = options.as_table().cloned().unwrap_or_default();

    told.retain(|option, _| written.contains_key(option));
    *options = Value::Table(told);
}

fn as_written(sections: Table) -> WrittenSections {
    sections
        .into_iter()
        .filter_map(|(section, options)| match options {
            Value::Table(options) => Some((
                section,
                options
                    .into_iter()
                    .map(|(option, value)| (option, in_words(value)))
                    .collect(),
            )),

            _ => None,
        })
        .collect()
}

fn in_words(value: Value) -> String {
    match value {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_written_is_kept_apart_from_the_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[server]\nport = 7200\naddress = \"::1\"\n").unwrap();

        let file = ConfigFile::load(&path).unwrap();

        assert_eq!(file.config.server.port, 7200);
        assert_eq!(
            file.written,
            BTreeMap::from([(
                "server".to_owned(),
                BTreeMap::from([
                    ("address".to_owned(), "::1".to_owned()),
                    ("port".to_owned(), "7200".to_owned())
                ])
            )])
        );
    }
}
