use std::{
    collections::BTreeMap, convert::Infallible, future::pending, io, path::Path, sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use tiller_machine::{
    Address, AllowedServices, Answer, Camera, Kernel, OutputLine, PowerAction, Service,
    ServiceAction, ServiceManager, Unit,
};
use tiller_protocol::calls::{
    cameras::{CameraFormat, CameraSize, ControlKind, DeviceControl, FrameSize, InputFormat},
    machine::{CanNode, ServiceState, V4l2Mode},
};

#[derive(Default)]
pub struct PretendLine(Mutex<bool>);

impl PretendLine {
    pub fn is_high_now(&self) -> bool {
        *self.0.lock()
    }
}

impl OutputLine for PretendLine {
    fn is_high(&self) -> io::Result<bool> {
        Ok(self.is_high_now())
    }

    fn drive(&self, is_high: bool) -> io::Result<()> {
        *self.0.lock() = is_high;

        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct PretendKernel {
    pub line: Arc<PretendLine>,
    pub spent: Arc<Mutex<Duration>>,
    pub controls_set: Arc<Mutex<Vec<(String, i32)>>>,
}

fn control(key: &str, kind: ControlKind, value: i32) -> DeviceControl {
    DeviceControl {
        key: key.to_owned(),
        name: key.to_owned(),
        kind,
        lowest: 0,
        highest: 100,
        step: 1,
        default: 50,
        value,
        choices: Vec::new(),
        is_inactive: false,
    }
}

impl Kernel for PretendKernel {
    fn architecture(&self) -> String {
        "aarch64".to_owned()
    }

    fn user(&self) -> u32 {
        1000
    }

    fn time_on_processors(&self) -> Duration {
        *self.spent.lock()
    }

    fn addresses(&self) -> Vec<Address> {
        let address = |interface, ip: &str, is_link_local| Address {
            interface,
            ip: ip.parse().unwrap(),
            is_link_local,
        };

        vec![
            address(3, "192.168.1.127", false),
            address(3, "fe80::1", true),
            address(2, "10.0.0.1", false),
        ]
    }

    fn can_bitrates(&self) -> BTreeMap<u32, u32> {
        BTreeMap::from([(4, 500_000)])
    }

    fn camera(&self, device: &Path) -> Option<Camera> {
        let capabilities = match device.file_name()?.to_str()? {
            "video0" => 0x0420_0001,
            "video1" => 0x04a0_0000,
            _ => return None,
        };

        Some(Camera {
            name: "HD Webcam".to_owned(),
            driver: "uvcvideo".to_owned(),
            bus: "usb-1.1".to_owned(),
            version: "6.1.21".to_owned(),
            capabilities,
            modes: vec![V4l2Mode {
                format: "MJPG".to_owned(),
                description: "Motion-JPEG".to_owned(),
                flags: vec!["COMPRESSED".to_owned()],
                resolutions: vec!["1920x1080".to_owned()],
            }],
            formats: vec![CameraFormat {
                format: InputFormat::Mjpeg,
                description: "Motion-JPEG".to_owned(),
                sizes: vec![CameraSize {
                    size: FrameSize::new(1920, 1080).unwrap(),
                    frame_rates: vec![30.0],
                }],
            }],
        })
    }

    fn camera_controls(&self, device: &Path) -> Vec<DeviceControl> {
        assert!(device.ends_with("dev/video0"));

        vec![
            control("exposure_time", ControlKind::Number, 50),
            control("focus", ControlKind::Number, 7),
            control("exposure_mode", ControlKind::Choice, 3),
        ]
    }

    fn set_camera_control(&self, _device: &Path, key: &str, value: i32) -> io::Result<()> {
        self.controls_set.lock().push((key.to_owned(), value));

        Ok(())
    }

    fn output_line(
        &self,
        chip: &Path,
        line: u32,
        is_high_at_first: bool,
    ) -> io::Result<Arc<dyn OutputLine>> {
        if !chip.ends_with("dev/gpiochip0") || line != 26 {
            return Err(io::ErrorKind::NotFound.into());
        }

        self.line.drive(is_high_at_first)?;

        Ok(self.line.clone())
    }

    fn unassigned_can_nodes(&self, interface: u32) -> io::Result<Vec<CanNode>> {
        assert_eq!(interface, 4);

        Ok(vec![CanNode {
            uuid: "11aabbccdd22".to_owned(),
            application: "Klipper".to_owned(),
        }])
    }
}

pub struct Run {
    pub active_state: &'static str,
    pub id: &'static str,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            active_state: "active",
            id: "first run",
        }
    }
}

#[derive(Clone, Default)]
pub struct PretendManager {
    pub units: Vec<&'static str>,
    pub inside: &'static str,
    pub done: Arc<Mutex<Vec<String>>>,
    pub run: Arc<Mutex<Run>>,
}

impl ServiceManager for PretendManager {
    fn loaded<'a>(&'a self, allowed: &'a AllowedServices) -> Answer<'a, Vec<Unit>> {
        Box::pin(async {
            Ok(self
                .units
                .iter()
                .filter(|name| allowed.kind_of(name).is_some())
                .map(|name| Unit {
                    name: (*name).to_owned(),
                    state: ServiceState {
                        active_state: self.run.lock().active_state.to_owned(),
                        sub_state: "running".to_owned(),
                    },
                })
                .collect())
        })
    }

    fn follow<'a>(
        &'a self,
        _allowed: &'a AllowedServices,
        _tell: &'a (dyn Fn(Unit) + Send + Sync),
    ) -> Answer<'a, Infallible> {
        Box::pin(pending())
    }

    fn last_run<'a>(&'a self, _service: &'a Service) -> Answer<'a, String> {
        Box::pin(async { Ok(self.run.lock().id.to_owned()) })
    }

    fn act<'a>(&'a self, action: ServiceAction, service: &'a Service) -> Answer<'a, ()> {
        self.done.lock().push(format!("{action} {}", service.name));

        Box::pin(async { Ok(()) })
    }

    fn power(&self, action: PowerAction) -> Answer<'_, ()> {
        self.done.lock().push(action.to_string());

        Box::pin(async { Ok(()) })
    }

    fn may_power(&self) -> Answer<'_, bool> {
        Box::pin(async { Ok(self.inside.is_empty()) })
    }

    fn virtualization(&self) -> Answer<'_, String> {
        Box::pin(async { Ok(self.inside.to_owned()) })
    }
}
