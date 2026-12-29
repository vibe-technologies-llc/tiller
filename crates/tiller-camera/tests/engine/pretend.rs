use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tempfile::TempDir;
use tiller_camera::{Answer, Bounds, Cameras, Device, Finder, Priority, Programs, Trials};
use tiller_protocol::calls::cameras::{
    CameraFormat, CameraName, CameraPhase, CameraSettings, CameraSize, CameraSource,
    CameraStanding, DeviceName, FrameSize, InputFormat,
};
use tokio::time::timeout;

use crate::ffmpeg::install_ffmpeg;

const PATIENCE: Duration = Duration::from_secs(20);
pub const INTEL: &str = "0x8086\n";
const PRETEND_RPICAM: &str = "#!/bin/sh\necho $$ >> \"$(dirname \"$0\")/started\"\nexec sleep 60\n";

type Adjustment = (BTreeMap<String, i32>, Vec<String>);

#[derive(Default)]
pub struct Plugged {
    pub devices: Mutex<BTreeMap<String, Device>>,
    pub adjusted: Mutex<Vec<Adjustment>>,
}

impl Finder for Plugged {
    fn find<'a>(&'a self, name: &'a DeviceName) -> Answer<'a, Option<Device>> {
        Box::pin(async { self.devices.lock().get(name.as_str()).cloned() })
    }

    fn adjust<'a>(
        &'a self,
        _name: &'a DeviceName,
        controls: BTreeMap<String, i32>,
        to_default: Vec<String>,
    ) -> Answer<'a, ()> {
        Box::pin(async { self.adjusted.lock().push((controls, to_default)) })
    }
}

pub struct Pretend {
    folder: TempDir,
    pub plugged: Arc<Plugged>,
    pub cameras: Cameras,
}

pub fn bounds() -> Bounds {
    Bounds {
        linger: Duration::from_millis(200),
        first_pause: Duration::from_millis(200),
        longest_pause: Duration::from_millis(400),
        settling: Duration::ZERO,
        ..Bounds::default()
    }
}

pub fn install_graphics(root: &Path, vendor: &str) {
    let devices = root.join("dev");
    let about = root.join("sys/class/drm/renderD128/device");

    fs::create_dir_all(devices.join("dri")).unwrap();
    fs::create_dir_all(&about).unwrap();
    fs::write(devices.join("dri/renderD128"), "").unwrap();
    fs::write(about.join("vendor"), vendor).unwrap();
}

pub fn install_driver_of_nvidia(root: &Path) {
    fs::create_dir_all(root.join("dev")).unwrap();
    fs::write(root.join("dev/nvidiactl"), "").unwrap();
}

impl Pretend {
    pub fn new(bounds: Bounds) -> Self {
        let folder = tempfile::tempdir().unwrap();

        install_ffmpeg(folder.path());
        install_graphics(&folder.path().join("computer"), INTEL);
        install_driver_of_nvidia(&folder.path().join("computer"));

        let programs = programs_in(folder.path());
        let plugged = Arc::new(Plugged::default());

        Self {
            cameras: Cameras::new(
                programs.clone(),
                Arc::clone(&plugged) as Arc<dyn Finder>,
                Trials::new(
                    programs,
                    folder.path().join("computer"),
                    bounds.encoder_trial,
                    None,
                ),
                bounds,
                4,
            ),
            plugged,
            folder,
        }
    }

    pub fn with(bounds: Bounds, settings: CameraSettings) -> Self {
        let pretend = Self::new(bounds);

        pretend.keep(settings);
        pretend
    }

    pub fn keep(&self, settings: CameraSettings) {
        self.cameras.keep([("one".to_owned(), settings)].into());
    }

    pub fn plug_in(&self, name: &str, format: InputFormat) {
        let offered = CameraFormat {
            format,
            description: String::new(),
            sizes: vec![CameraSize {
                size: FrameSize::new(1280, 720).unwrap(),
                frame_rates: vec![30.0],
            }],
        };

        self.plugged.devices.lock().insert(
            name.to_owned(),
            Device {
                path: PathBuf::from("/dev/pretend"),
                formats: vec![offered],
            },
        );
    }

    pub fn put(&self, name: &str, text: &str) {
        fs::write(self.folder.path().join(name), text).unwrap();
    }

    pub fn take_away(&self, name: &str) {
        fs::remove_file(self.folder.path().join(name)).unwrap();
    }

    pub fn started(&self) -> Vec<u32> {
        processes_started_in(self.folder.path())
    }

    pub fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.folder.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    pub async fn until(&self, is_so: impl Fn(&CameraStanding) -> bool) -> CameraStanding {
        let mut changes = self.cameras.changes();

        timeout(PATIENCE, async {
            loop {
                let standing = self.cameras.standing("one");

                if is_so(&standing) {
                    return standing;
                }

                changes.changed().await.unwrap();
            }
        })
        .await
        .unwrap_or_else(|_| panic!("still {:?}", self.cameras.standing("one")))
    }

    pub async fn until_it_is(&self, phase: CameraPhase) -> CameraStanding {
        self.until(|standing| standing.phase == phase).await
    }
}

pub fn programs_in(folder: &Path) -> Programs {
    Programs::in_folders([folder.to_owned()]).at_priority(Priority::Inherited)
}

pub fn real_programs() -> Programs {
    Programs::usual(None).at_priority(Priority::Inherited)
}

pub fn processes_started_in(folder: &Path) -> Vec<u32> {
    fs::read_to_string(folder.join("started"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.parse().ok())
        .collect()
}

pub fn is_running(process: u32) -> bool {
    fs::read_to_string(format!("/proc/{process}/stat")).is_ok_and(|about| !about.contains(") Z "))
}

pub fn test_picture() -> CameraSettings {
    settings_for(CameraSource::TestPicture)
}

pub fn install_rpicam(folder: &Path) {
    let program = folder.join("rpicam-vid");

    fs::write(&program, PRETEND_RPICAM).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn raspberry_pi() -> CameraSettings {
    settings_for(CameraSource::RaspberryPi(0))
}

pub fn device(name: &str) -> CameraSettings {
    settings_for(CameraSource::Device(name.to_owned().try_into().unwrap()))
}

fn settings_for(source: CameraSource) -> CameraSettings {
    CameraSettings::new(CameraName::nearest("Bed"), source)
}
