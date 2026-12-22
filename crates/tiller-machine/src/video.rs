use tiller_protocol::calls::machine::V4l2Device;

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

pub fn devices(tree: &Tree, kernel: &dyn Kernel) -> Vec<V4l2Device> {
    let by_path = links(tree, BY_PATH);
    let by_id = links(tree, BY_ID);

    let mut devices = tree
        .names(DEVICES)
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
        .collect::<Vec<_>>();

    devices.sort_by_key(|device| number_in(&device.device_name));
    devices
}

fn number_in(name: &str) -> Option<u32> {
    name.trim_start_matches(|sign: char| !sign.is_ascii_digit())
        .parse()
        .ok()
}
