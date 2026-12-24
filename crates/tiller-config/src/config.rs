use std::{
    collections::BTreeMap,
    env,
    net::{IpAddr, Ipv6Addr},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    CloudflareSection, ConfigError, ConfigFile, GcodeStoreSize, HostPattern, MqttSection, Network,
    OriginPattern, PowerSection, PurgeSection, RepositorySection, SensorSection, ServiceName,
    SpoolmanSection, StoreSize, StreamerPath, StreamerSection, TemperatureStoreSize,
    TransitionDelay, UpdatesSection, WebcamSection, WledSection,
};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerSection,
    pub access: AccessSection,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloudflare: Option<CloudflareSection>,
    pub klippy: KlippySection,
    pub files: FilesSection,
    pub machine: MachineSection,
    pub purge: PurgeSection,
    pub data_store: DataStoreSection,
    pub job_queue: JobQueueSection,
    pub cameras: CamerasSection,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mqtt: Option<MqttSection>,
    pub webcam: BTreeMap<String, WebcamSection>,
    pub power: BTreeMap<String, PowerSection>,
    pub sensor: BTreeMap<String, SensorSection>,
    pub wled: BTreeMap<String, WledSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spoolman: Option<SpoolmanSection>,
    pub updates: UpdatesSection,
    pub repository: BTreeMap<String, RepositorySection>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerSection {
    pub address: IpAddr,
    pub port: u16,
    pub web_port: Option<u16>,
    pub announce: bool,
    pub allowed_origins: Vec<OriginPattern>,
    pub allowed_hosts: Vec<HostPattern>,
}

impl Default for ServerSection {
    fn default() -> Self {
        Self {
            address: IpAddr::V6(Ipv6Addr::UNSPECIFIED),
            port: 7125,
            web_port: None,
            announce: true,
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
    pub linked: Vec<PathBuf>,
    pub enable_object_processing: bool,
    pub queue_gcode_uploads: bool,
}

impl FilesSection {
    pub fn data_folder(&self) -> Option<PathBuf> {
        self.data
            .clone()
            .or_else(|| Some(home_folder()?.join("printer_data")))
    }
}

pub fn home_folder() -> Option<PathBuf> {
    env::home_dir().filter(|home| home.is_absolute())
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MachineSection {
    pub services: Vec<ServiceName>,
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

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct JobQueueSection {
    pub load_on_startup: bool,
    pub automatic_transition: bool,
    pub job_transition_delay: TransitionDelay,
    pub job_transition_gcode: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CamerasSection {
    pub programs: Option<PathBuf>,
    pub paths: BTreeMap<StreamerPath, StreamerSection>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        ConfigFile::load(path).map(|file| file.config)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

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
    fn a_printer_is_announced_until_its_owner_says_no() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[server]\nannounce = false\n").unwrap();

        assert!(!Config::load(&path).unwrap().server.announce);
        assert!(ServerSection::default().announce);
    }

    #[test]
    fn data_is_where_the_owner_says_and_otherwise_at_home() {
        let said = FilesSection {
            data: Some("/srv/printer".into()),
            ..FilesSection::default()
        };
        let unsaid = FilesSection::default();

        assert_eq!(said.data_folder().unwrap(), Path::new("/srv/printer"));
        assert!(unsaid.data_folder().unwrap().ends_with("printer_data"));
    }

    #[test]
    fn uploads_are_left_as_they_came_unless_the_owner_says_otherwise() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[files]\nenable_object_processing = true\n").unwrap();

        assert!(Config::load(&path).unwrap().files.enable_object_processing);
        assert!(!FilesSection::default().enable_object_processing);
    }

    #[test]
    fn links_lead_nowhere_else_until_the_owner_lists_a_folder() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(&path, "[files]\nlinked = [\"/home/pi/mainsail-config\"]\n").unwrap();

        let said = Config::load(&path).unwrap().files;
        let unsaid = FilesSection::default();

        assert_eq!(said.linked, [Path::new("/home/pi/mainsail-config")]);
        assert_eq!(unsaid.linked, Vec::<PathBuf>::new());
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
    fn no_print_starts_by_itself_unless_the_owner_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");
        let unsaid = Config::default();

        assert!(!unsaid.job_queue.automatic_transition);
        assert!(!unsaid.job_queue.load_on_startup);
        assert!(!unsaid.files.queue_gcode_uploads);

        fs::write(
            &path,
            "[job_queue]\nautomatic_transition = true\njob_transition_delay = 90\n",
        )
        .unwrap();

        let said = Config::load(&path).unwrap().job_queue;

        assert!(said.automatic_transition);
        assert_eq!(said.job_transition_delay.get(), Duration::from_secs(90));
        assert_eq!(said.job_transition_gcode, "");
    }

    #[test]
    fn a_camera_takes_moonrakers_defaults_and_needs_a_stream() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");

        fs::write(
            &path,
            "[webcam.door]\nstream_url = \"/webcam/?action=stream\"\n",
        )
        .unwrap();

        let camera = Config::load(&path).unwrap().webcam.remove("door").unwrap();

        assert_eq!(camera.stream_url, "/webcam/?action=stream");
        assert_eq!(camera.snapshot_url, "");
        assert_eq!(camera.location, "printer");
        assert_eq!(camera.service, "mjpegstreamer");
        assert_eq!(camera.icon, "mdiWebcam");
        assert_eq!((camera.target_fps, camera.target_fps_idle), (15, 5));
        assert_eq!(camera.aspect_ratio.as_str(), "4:3");
        assert!(camera.enabled);

        for (written, is_accepted) in [
            ("stream_url = \"/s\"\nrotation = 270", true),
            ("stream_url = \"/s\"\nrotation = 45", false),
            ("stream_url = \"/s\"\naspect_ratio = \"16:9\"", true),
            ("stream_url = \"/s\"\naspect_ratio = \"wide\"", false),
            ("snapshot_url = \"/s\"", false),
        ] {
            fs::write(&path, format!("[webcam.door]\n{written}\n")).unwrap();

            assert_eq!(Config::load(&path).is_ok(), is_accepted, "{written}");
        }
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
