use std::path::Path;

use tiller_protocol::calls::machine::UsbDevice;

use crate::{tree::Tree, usb_ids::UsbIds};

const DEVICES: &str = "sys/bus/usb/devices";
const NO_CLASS_OF_ITS_OWN: &str = "00";

pub fn devices(tree: &Tree) -> Vec<UsbDevice> {
    let names = tree.names(DEVICES);

    if names.is_empty() {
        return Vec::new();
    }

    let ids = UsbIds::read(tree);

    names
        .iter()
        .filter_map(|name| device(tree, &ids, &format!("{DEVICES}/{name}")))
        .collect()
}

fn device(tree: &Tree, ids: &UsbIds, folder: &str) -> Option<UsbDevice> {
    let told = |name: &str| tree.line(format!("{folder}/{name}"));
    let id = |name: &str| told(name).map(|id| id.to_lowercase());

    let device_num = tree.number(format!("{folder}/devnum"))?;
    let bus_num = tree.number(format!("{folder}/busnum"))?;
    let vendor_id = id("idVendor")?;
    let product_id = id("idProduct")?;
    let class = id("bDeviceClass")?;
    let subclass = id("bDeviceSubClass")?;
    let protocol = id("bDeviceProtocol")?;

    let vendor = ids.vendor(&vendor_id);
    let product = ids.product(&vendor_id, &product_id);
    let describes_itself = class != NO_CLASS_OF_ITS_OWN;
    let named = |path: &[&str]| describes_itself.then(|| ids.class(path)).flatten();

    Some(UsbDevice {
        device_num,
        bus_num,
        usb_location: location(bus_num, device_num),
        manufacturer: told("manufacturer").or_else(|| vendor.map(str::to_owned)),
        product: told("product").or_else(|| product.map(str::to_owned)),
        serial: told("serial"),
        class: named(&[&class]),
        subclass: named(&[&class, &subclass]),
        protocol: named(&[&class, &subclass, &protocol]),
        description: vendor.map(|vendor| match product {
            Some(product) => format!("{vendor} {product}"),
            None => vendor.to_owned(),
        }),
        vendor_id,
        product_id,
    })
}

pub fn location_above(tree: &Tree, device: &Path) -> Option<String> {
    device.ancestors().find_map(|folder| {
        let bus = tree.number(folder.join("busnum"))?;
        let device = tree.number(folder.join("devnum"))?;

        Some(location(bus, device))
    })
}

fn location(bus: u32, device: u32) -> String {
    format!("{bus}:{device}")
}
