use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SensorFolder {
    Hwmon,
    Thermal,
    Iio,
    OneWire,
}

impl SensorFolder {
    pub const ALL: [Self; 4] = [Self::Hwmon, Self::Thermal, Self::Iio, Self::OneWire];

    pub fn path(self) -> &'static str {
        match self {
            Self::Hwmon => "/sys/class/hwmon",
            Self::Thermal => "/sys/class/thermal",
            Self::Iio => "/sys/bus/iio/devices",
            Self::OneWire => "/sys/bus/w1/devices",
        }
    }

    pub fn names_a_device_in(self) -> &'static str {
        match self {
            Self::Hwmon | Self::Iio | Self::OneWire => "name",
            Self::Thermal => "type",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SensorFile {
    pub folder: SensorFolder,
    pub device: String,
    pub file: String,
}

impl SensorFile {
    fn read(written: &str) -> Option<Self> {
        SensorFolder::ALL.into_iter().find_map(|folder| {
            let (device, file) = written
                .strip_prefix(folder.path())?
                .strip_prefix('/')?
                .split_once('/')?;

            (is_a_plain_name(device) && is_a_plain_name(file)).then(|| Self {
                folder,
                device: device.to_owned(),
                file: file.to_owned(),
            })
        })
    }
}

fn is_a_plain_name(name: &str) -> bool {
    !name.starts_with('.')
        && !name.is_empty()
        && name
            .chars()
            .all(|sign| sign.is_ascii_alphanumeric() || "_-.:".contains(sign))
}

impl TryFrom<String> for SensorFile {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(&written).ok_or(ConfigError::SensorFile { file: written })
    }
}

impl From<SensorFile> for String {
    fn from(file: SensorFile) -> Self {
        file.to_string()
    }
}

impl Display for SensorFile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}/{}/{}",
            self.folder.path(),
            self.device,
            self.file
        )
    }
}
