use tiller_protocol::calls::machine::{SerialDevice, SerialKind, UsbDevice, V4l2Device};

use super::{MachineDeed, part::Part};
use crate::{Session, format, natural};

const MAKER_OF_ROOT_HUBS: &str = "1d6b";
const A_THOUSAND: i64 = 1000;
const A_MILLION: i64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceGroup {
    pub title: &'static str,
    pub rows: Vec<DeviceRow>,
    pub blank: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRow {
    pub name: String,
    pub words: String,
    pub path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanRow {
    pub interface: String,
    pub words: String,
    pub deed: MachineDeed,
    pub boards: Option<Vec<DeviceRow>>,
}

impl DeviceRow {
    pub const COPIED: &str = "Copied";
    pub const NOT_COPIED: &str = "It could not be copied. Mark it and copy it by hand.";
}

impl DeviceGroup {
    pub const TITLE: &str = "Devices";
    pub const LOOK_AGAIN: &str = "Look again";

    pub fn all(session: &Session) -> Vec<Self> {
        let computer = session.computer();

        [
            Self::of("USB", "Nothing is plugged in.", computer.usb(), |devices| {
                devices
                    .iter()
                    .filter(|device| device.vendor_id != MAKER_OF_ROOT_HUBS)
                    .map(on_usb)
                    .collect()
            }),
            Self::of(
                "Serial ports",
                "There is no serial port.",
                computer.serial(),
                |devices| devices.iter().map(serial_port).collect(),
            ),
            Self::of(
                "Cameras",
                "No camera is plugged in.",
                computer.video(),
                |devices| {
                    let of_the_camera_port = devices.libcamera_devices.iter().map(|camera| {
                        let name = camera.model.clone().unwrap_or_default();

                        row([name, camera.libcamera_id.clone()], String::new(), None)
                    });

                    devices
                        .v4l2_devices
                        .iter()
                        .map(camera)
                        .chain(of_the_camera_port)
                        .collect()
                },
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn of<T: PartialEq>(
        title: &'static str,
        nothing: &'static str,
        part: &Part<T>,
        rows: impl FnOnce(&T) -> Vec<DeviceRow>,
    ) -> Option<Self> {
        if part.is_absent() {
            return None;
        }

        let mut rows = part.told().map_or_default(rows);

        rows.sort_by(|one, other| natural::by_name(&one.name, &other.name));

        let blank = if !rows.is_empty() {
            ""
        } else if let Some(problem) = part.problem() {
            problem
        } else if part.told().is_some() {
            nothing
        } else {
            return None;
        };

        Some(Self {
            title,
            blank: blank.to_owned(),
            rows,
        })
    }
}

impl CanRow {
    pub const TITLE: &str = "CAN bus";

    pub fn all(session: &Session) -> Vec<Self> {
        let computer = session.computer();
        let Some(system) = computer.system().told() else {
            return Vec::new();
        };

        system
            .canbus
            .iter()
            .map(|(interface, port)| Self {
                interface: interface.clone(),
                words: joined([speed(port.bitrate), port.driver.clone()]),
                deed: MachineDeed::LookForBoards {
                    interface: interface.clone(),
                },
                boards: computer.boards_on(interface).map(|boards| {
                    boards
                        .iter()
                        .map(|board| {
                            row(
                                [board.application.clone(), "Board".to_owned()],
                                String::new(),
                                Some(board.uuid.clone()),
                            )
                        })
                        .collect()
                }),
            })
            .collect()
    }

    pub fn found(&self) -> Option<String> {
        self.boards.as_ref().map(|boards| {
            if boards.is_empty() {
                "No board answered that Klipper does not hold already.".to_owned()
            } else {
                format!(
                    "{} answered that Klipper does not hold already.",
                    format::counted(boards.len(), "board")
                )
            }
        })
    }
}

fn on_usb(device: &UsbDevice) -> DeviceRow {
    let maker = device.manufacturer.clone().unwrap_or_default();
    let product = device
        .product
        .clone()
        .or_else(|| device.description.clone())
        .unwrap_or_default();
    let ids = format!("{}:{}", device.vendor_id, device.product_id);

    row([product, maker.clone()], joined([maker, ids]), None)
}

fn serial_port(port: &SerialDevice) -> DeviceRow {
    let path = port
        .path_by_id
        .clone()
        .or_else(|| port.path_by_hardware.clone())
        .unwrap_or_else(|| port.device_path.clone());
    let kind = match port.device_type {
        SerialKind::Usb => "over USB",
        SerialKind::HardwareUart => "of the computer itself",
        SerialKind::Unknown => "",
    };

    DeviceRow {
        name: port.device_path.clone(),
        words: joined([kind.to_owned(), port.driver_name.clone()]),
        path: Some(path),
    }
}

fn camera(camera: &V4l2Device) -> DeviceRow {
    let path = camera
        .path_by_id
        .clone()
        .or_else(|| camera.path_by_hardware.clone())
        .unwrap_or_else(|| camera.device_path.clone());

    row(
        [camera.camera_name.clone(), camera.device_name.clone()],
        joined([camera.device_path.clone(), camera.driver_name.clone()]),
        Some(path),
    )
}

fn row(names: [String; 2], words: String, path: Option<String>) -> DeviceRow {
    let name = names
        .into_iter()
        .find(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "Without a name".to_owned());

    DeviceRow { name, words, path }
}

fn joined(parts: [String; 2]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn speed(bits: i64) -> String {
    if bits <= 0 {
        "Not running".to_owned()
    } else if bits % A_MILLION == 0 {
        format!("{} Mbit/s", bits / A_MILLION)
    } else {
        format!("{} kbit/s", bits / A_THOUSAND)
    }
}
