use std::{collections::BTreeMap, path::Path};

use tiller_protocol::calls::{
    cameras::{CameraFormat, ControlKind, DeviceControl},
    machine::V4l2Device,
};

use crate::{Kernel, serial::links, tree::Tree, usb};

const DEVICES: &str = "sys/class/video4linux";
const BY_PATH: &str = "dev/v4l/by-path";
const BY_ID: &str = "dev/v4l/by-id";

const VIDEO_CAPTURE: u32 = 1;
const CAPABILITIES: [(u32, &str); 29] = [
    (VIDEO_CAPTURE, "VIDEO_CAPTURE"),
    (1 << 1, "VIDEO_OUTPUT"),
    (1 << 2, "VIDEO_OVERLAY"),
    (1 << 4, "VBI_CAPTURE"),
    (1 << 5, "VBI_OUTPUT"),
    (1 << 6, "SLICED_VBI_CAPTURE"),
    (1 << 7, "SLICED_VBI_OUTPUT"),
    (1 << 8, "RDS_CAPTURE"),
    (1 << 9, "VIDEO_OUTPUT_OVERLAY"),
    (1 << 10, "HW_FREQ_SEEK"),
    (1 << 11, "RDS_OUTPUT"),
    (1 << 12, "VIDEO_CAPTURE_MPLANE"),
    (1 << 13, "VIDEO_OUTPUT_MPLANE"),
    (1 << 14, "VIDEO_M2M_MPLANE"),
    (1 << 15, "VIDEO_M2M"),
    (1 << 16, "TUNER"),
    (1 << 17, "AUDIO"),
    (1 << 18, "RADIO"),
    (1 << 19, "MODULATOR"),
    (1 << 20, "SDR_CAPTURE"),
    (1 << 21, "EXT_PIX_FORMAT"),
    (1 << 22, "SDR_OUTPUT"),
    (1 << 23, "META_CAPTURE"),
    (1 << 24, "READWRITE"),
    (1 << 26, "STREAMING"),
    (1 << 27, "META_OUTPUT"),
    (1 << 28, "TOUCH"),
    (1 << 29, "IO_MC"),
    (1 << 31, "SET_DEVICE_CAPS"),
];

const PARTS_OF_A_PI: [&str; 7] = [
    "bcm2835-codec",
    "bcm2835-isp",
    "bcm2835 mmal",
    "pispbe",
    "rp1-cfe",
    "rpi-hevc-dec",
    "unicam",
];

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureDevice {
    pub path: String,
    pub stable_names: Vec<String>,
    pub name: String,
    pub formats: Vec<CameraFormat>,
}

impl CaptureDevice {
    pub fn stablest_name(&self) -> &str {
        self.stable_names.first().unwrap_or(&self.path)
    }

    pub fn is_called(&self, name: &str) -> bool {
        self.path == name || self.stable_names.iter().any(|stable| stable == name)
    }
}

pub fn capture_devices(tree: &Tree, kernel: &dyn Kernel) -> Vec<CaptureDevice> {
    let (by_id, by_path) = (links(tree, BY_ID), links(tree, BY_PATH));

    names_by_number(tree)
        .into_iter()
        .filter_map(|name| {
            let camera = kernel.camera(&tree.path(format!("dev/{name}")))?;

            let is_a_camera = camera.capabilities & VIDEO_CAPTURE != 0
                && !camera.formats.is_empty()
                && !PARTS_OF_A_PI.contains(&camera.driver.as_str());

            is_a_camera.then(|| CaptureDevice {
                stable_names: [&by_id, &by_path]
                    .into_iter()
                    .filter_map(|links| links.get(&name).cloned())
                    .collect(),
                path: format!("/dev/{name}"),
                name: camera.name,
                formats: camera.formats,
            })
        })
        .collect()
}

pub fn set_controls(
    kernel: &dyn Kernel,
    device: &Path,
    values: &BTreeMap<String, i32>,
    to_default: &[String],
) {
    let offered = kernel.camera_controls(device);
    let (numbers, modes): (Vec<_>, Vec<_>) = offered
        .iter()
        .partition(|control| control.kind == ControlKind::Number);

    for control in modes.into_iter().chain(numbers) {
        let wanted = values
            .get(&control.key)
            .copied()
            .or_else(|| to_default.contains(&control.key).then_some(control.default));

        if let Some(wanted) = wanted.map(|wanted| fitting(control, wanted))
            && wanted != control.value
            && let Err(error) = kernel.set_camera_control(device, &control.key, wanted)
        {
            tracing::debug!(control = control.key, %error, "a camera did not take a value");
        }
    }
}

fn fitting(control: &DeviceControl, wanted: i32) -> i32 {
    wanted.clamp(control.lowest, control.highest.max(control.lowest))
}

fn names_by_number(tree: &Tree) -> Vec<String> {
    let mut names = tree.names(DEVICES);

    names.sort_by_key(|name| number_in(name));
    names
}

pub fn devices(tree: &Tree, kernel: &dyn Kernel) -> Vec<V4l2Device> {
    let by_path = links(tree, BY_PATH);
    let by_id = links(tree, BY_ID);

    names_by_number(tree)
        .into_iter()
        .filter_map(|name| {
            let camera = kernel.camera(&tree.path(format!("dev/{name}")))?;

            if camera.capabilities & VIDEO_CAPTURE == 0 {
                return None;
            }

            let device = tree.resolved(format!("{DEVICES}/{name}/device"));

            Some(V4l2Device {
                device_path: format!("/dev/{name}"),
                camera_name: camera.name,
                driver_name: camera.driver,
                alt_name: tree.line(format!("{DEVICES}/{name}/name")),
                hardware_bus: camera.bus,
                capabilities: CAPABILITIES
                    .iter()
                    .filter(|(bit, _)| camera.capabilities & bit != 0)
                    .map(|(_, capability)| (*capability).to_owned())
                    .collect(),
                version: camera.version,
                path_by_hardware: by_path.get(&name).cloned(),
                path_by_id: by_id.get(&name).cloned(),
                usb_location: device.and_then(|device| usb::location_above(tree, &device)),
                modes: camera.modes,
                device_name: name,
            })
        })
        .collect()
}

fn number_in(name: &str) -> Option<u32> {
    name.trim_start_matches(|sign: char| !sign.is_ascii_digit())
        .parse()
        .ok()
}
