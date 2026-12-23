use std::{
    env,
    net::{IpAddr, Ipv6Addr},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    ConfigError, ConfigFile, GcodeStoreSize, HostPattern, Network, OriginPattern, ServiceName,
    StoreSize, TemperatureStoreSize,
};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerSection,
    pub access: AccessSection,
    pub klippy: KlippySection,
    pub files: FilesSection,
    pub machine: MachineSection,
    pub purge: PurgeSection,
    pub data_store: DataStoreSection,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerSection {
    pub address: IpAddr,
    pub port: u16,
    pub web_port: Option<u16>,
    pub allowed_origins: Vec<OriginPattern>,
    pub allowed_hosts: Vec<HostPattern>,
}

impl Default for ServerSection {
    fn default() -> Self {
        Self {
            address: IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            port: 7125,
            web_port: None,
            allowed_origins: Vec::new(),
            allowed_hosts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessSection {
    pub trusted_networks: Vec<Network>,
    pub trusted_proxies: Vec<Network>,
    pub force_logins: bool,
}

impl Default for AccessSection {
    fn default() -> Self {
        Self {
            trusted_networks: Network::at_home(),
            trusted_proxies: Network::this_machine(),
            force_logins: false,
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
    pub klipper: Option<PathBuf>,
}

impl FilesSection {
    pub fn data_folder(&self) -> Option<PathBuf> {
        self.data.clone().or_else(|| at_home("printer_data"))
    }

    pub fn klipper_folder(&self) -> Option<PathBuf> {
        self.klipper.clone().or_else(|| at_home("klipper"))
    }
}

fn at_home(folder: &str) -> Option<PathBuf> {
    env::home_dir()
        .filter(|home| home.is_absolute())
        .map(|home| home.join(folder))
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineSection {
    pub services: Vec<ServiceName>,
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
    pub bed_margin_mm: f64,
    pub tip_distance_mm: f64,
    pub retract_mm: f64,
}

impl Default for PurgeSection {
    fn default() -> Self {
        Self {
            style: PurgeStyle::Line,
            length_mm: 30.0,
            flow_mm3_per_s: 12.0,
            height_mm: 0.8,
            margin_mm: 10.0,
            bed_margin_mm: 5.0,
            tip_distance_mm: 0.0,
            retract_mm: 0.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DataStoreSection {
    pub temperature_store_size: TemperatureStoreSize,
    pub gcode_store_size: GcodeStoreSize,
}

impl Default for DataStoreSection {
    fn default() -> Self {
        Self {
            temperature_store_size: StoreSize::within_bounds(1200),
            gcode_store_size: StoreSize::within_bounds(1000),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        ConfigFile::load(path).map(|file| file.config)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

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
    fn a_purge_section_without_the_newer_settings_takes_their_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");
        let older = "[purge]\nstyle = \"blob\"\nlength_mm = 20.0\nflow_mm3_per_s = 8.0\n\
                     height_mm = 0.6\nmargin_mm = 7.0\ntip_distance_mm = 2.0\n";

        fs::write(&path, older).unwrap();

        assert_eq!(
            Config::load(&path).unwrap().purge,
            PurgeSection {
                style: PurgeStyle::Blob,
                length_mm: 20.0,
                flow_mm3_per_s: 8.0,
                height_mm: 0.6,
                margin_mm: 7.0,
                bed_margin_mm: 5.0,
                tip_distance_mm: 2.0,
                retract_mm: 0.5,
            }
        );
    }

    #[test]
    fn files_are_where_the_owner_says_and_otherwise_where_klipper_puts_them() {
        let said = FilesSection {
            data: Some("/srv/printer".into()),
            klipper: Some("/opt/klipper".into()),
        };
        let unsaid = FilesSection::default();

        assert_eq!(said.data_folder().unwrap(), Path::new("/srv/printer"));
        assert_eq!(said.klipper_folder().unwrap(), Path::new("/opt/klipper"));
        assert!(unsaid.data_folder().unwrap().ends_with("printer_data"));
        assert!(unsaid.klipper_folder().unwrap().ends_with("klipper"));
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

    #[test]
    fn the_stores_keep_moonrakers_sizes_unless_told_otherwise() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[data_store]\ngcode_store_size = 50\n").unwrap();

        let said = Config::load(&path).unwrap().data_store;
        let unsaid = DataStoreSection::default();

        assert_eq!(said.temperature_store_size.get(), 1200);
        assert_eq!(said.gcode_store_size.get(), 50);
        assert_eq!(unsaid.gcode_store_size.get(), 1000);
    }

    #[test]
    fn a_store_too_large_for_the_machine_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        for (written, is_accepted) in [
            ("temperature_store_size = 21600", true),
            ("temperature_store_size = 21601", false),
            ("temperature_store_size = -1", false),
            ("gcode_store_size = 0", true),
            ("gcode_store_size = 10000", true),
            ("gcode_store_size = 10001", false),
        ] {
            fs::write(&path, format!("[data_store]\n{written}\n")).unwrap();

            assert_eq!(Config::load(&path).is_ok(), is_accepted, "{written}");
        }
    }
}
