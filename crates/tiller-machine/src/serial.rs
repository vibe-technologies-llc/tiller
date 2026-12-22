use std::{collections::HashMap, path::Path};

use tiller_protocol::calls::machine::{SerialDevice, SerialKind};

use crate::{tree::Tree, usb};

const TERMINALS: &str = "sys/class/tty";
const BY_PATH: &str = "dev/serial/by-path";
const BY_ID: &str = "dev/serial/by-id";
const DRIVERS_THAT_ONLY_PASS_ON: [&str; 2] = ["ctrl", "port"];
const NOTHING_IS_THERE: u32 = 0;

pub fn devices(tree: &Tree) -> Vec<SerialDevice> {
    let by_path = links(tree, BY_PATH);
    let by_id = links(tree, BY_ID);

    tree.names(TERMINALS)
        .into_iter()
        .filter_map(|name| {
            let folder = format!("{TERMINALS}/{name}");
            let device = tree.resolved(format!("{folder}/device"))?;
            let is_a_uart =
                tree.has(format!("{folder}/uartclk")) && tree.has(format!("{folder}/port"));

            if is_a_uart && tree.number(format!("{folder}/type")) == Some(NOTHING_IS_THERE) {
                return None;
            }

            let usb_location = if is_a_uart {
                None
            } else {
                usb::location_above(tree, &device)
            };

            Some(SerialDevice {
                device_type: match &usb_location {
                    _ if is_a_uart => SerialKind::HardwareUart,
                    Some(_) => SerialKind::Usb,
                    None => SerialKind::Unknown,
                },
                device_path: format!("/dev/{name}"),
                driver_name: driver_above(tree, &device).unwrap_or_default(),
                path_by_hardware: by_path.get(&name).cloned(),
                path_by_id: by_id.get(&name).cloned(),
                usb_location,
                device_name: name,
            })
        })
        .collect()
}

pub fn links(tree: &Tree, folder: &str) -> HashMap<String, String> {
    tree.names(folder)
        .into_iter()
        .filter_map(|link| {
            let device = tree.name_linked_to(format!("{folder}/{link}"))?;

            Some((device, format!("/{folder}/{link}")))
        })
        .collect()
}

fn driver_above(tree: &Tree, device: &Path) -> Option<String> {
    device
        .ancestors()
        .filter_map(|folder| tree.name_linked_to(folder.join("driver")))
        .find(|driver| !DRIVERS_THAT_ONLY_PASS_ON.contains(&&**driver))
}
