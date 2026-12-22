use std::{
    fs, io,
    net::{IpAddr, Ipv6Addr},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerSection,
    pub klippy: KlippySection,
    pub files: FilesSection,
    pub purge: PurgeSection,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerSection {
    pub address: IpAddr,
    pub port: u16,
    pub web_port: Option<u16>,
}

impl Default for ServerSection {
    fn default() -> Self {
        Self {
            address: IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            port: 7125,
            web_port: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct KlippySection {
    pub socket: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilesSection {
    pub data: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PurgeStyle {
    #[default]
    Line,
    Blob,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PurgeSection {
    pub style: PurgeStyle,
    pub length_mm: f64,
    pub flow_mm3_per_s: f64,
    pub height_mm: f64,
    pub margin_mm: f64,
    pub tip_distance_mm: f64,
}

impl Default for PurgeSection {
    fn default() -> Self {
        Self {
            style: PurgeStyle::Line,
            length_mm: 30.0,
            flow_mm3_per_s: 12.0,
            height_mm: 0.8,
            margin_mm: 10.0,
            tip_distance_mm: 0.0,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),

            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_owned(),
                    source,
                });
            }
        };

        toml::from_str(&text).map_err(|source| ConfigError::Parse {
            path: path.to_owned(),
            source,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_means_the_defaults() {
        let folder = tempfile::tempdir().unwrap();

        assert_eq!(
            Config::load(&folder.path().join("tiller.toml")).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn a_misspelt_key_is_refused_by_name() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[server]\nprot = 80\n").unwrap();

        let ConfigError::Parse { source, .. } = Config::load(&path).unwrap_err() else {
            panic!("a parse error was expected");
        };

        assert!(source.message().contains("prot"));
    }
}
