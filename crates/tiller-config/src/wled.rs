use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::{ConfigError, DeviceAddress};

const PRESETS: RangeInclusive<i64> = 1..=250;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct WledPreset(i64);

impl WledPreset {
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl TryFrom<i64> for WledPreset {
    type Error = ConfigError;

    fn try_from(preset: i64) -> Result<Self, Self::Error> {
        if PRESETS.contains(&preset) {
            Ok(Self(preset))
        } else {
            Err(ConfigError::WledPreset(preset))
        }
    }
}

impl From<WledPreset> for i64 {
    fn from(preset: WledPreset) -> Self {
        preset.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct LightLevel(f64);

impl LightLevel {
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl Default for LightLevel {
    fn default() -> Self {
        Self(0.5)
    }
}

impl TryFrom<f64> for LightLevel {
    type Error = ConfigError;

    fn try_from(level: f64) -> Result<Self, Self::Error> {
        if (0.0..=1.0).contains(&level) {
            Ok(Self(level))
        } else {
            Err(ConfigError::LightLevel(level))
        }
    }
}

impl From<LightLevel> for f64 {
    fn from(level: LightLevel) -> Self {
        level.0
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WledSection {
    pub address: DeviceAddress,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_preset: Option<WledPreset>,
    #[serde(default)]
    pub initial_red: LightLevel,
    #[serde(default)]
    pub initial_green: LightLevel,
    #[serde(default)]
    pub initial_blue: LightLevel,
    #[serde(default)]
    pub initial_white: LightLevel,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(options: &str) -> Result<WledSection, toml::de::Error> {
        toml::from_str(options)
    }

    #[test]
    fn a_wled_needs_nothing_but_where_it_is() {
        let section = read("address = \"wled.lan\"").unwrap();

        assert_eq!(section.address.to_string(), "wled.lan");
        assert_eq!(section.initial_preset, None);
        assert!((section.initial_red.get() - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn what_a_wled_cannot_take_is_refused_in_words() {
        let refused = |options: &str| {
            read(&format!("address = \"wled.lan\"\n{options}"))
                .unwrap_err()
                .to_string()
        };

        assert!(refused("initial_preset = 0").contains("from 1 to 250, not 0"));
        assert!(refused("initial_red = 1.5").contains("from 0 to 1, not 1.5"));
        assert!(refused("serial = \"/dev/ttyUSB0\"").contains("unknown field"));
        assert!(read("address = \"http://wled.lan\"").is_err());
        assert!(read("").is_err());
    }
}
