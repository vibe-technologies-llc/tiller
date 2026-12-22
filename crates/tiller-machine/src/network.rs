use std::collections::BTreeMap;

use tiller_protocol::calls::machine::{CanInterface, IpAddress, IpFamily, NetworkInterface};

use crate::{Kernel, tree::Tree};

const INTERFACES: &str = "sys/class/net";
const ETHERNET: u32 = 1;
const CAN: u32 = 280;
const IS_UP: u64 = 1;
const BITRATE_NOT_TOLD: i64 = -1;

pub fn interfaces(tree: &Tree, kernel: &dyn Kernel) -> BTreeMap<String, NetworkInterface> {
    let addresses = kernel.addresses();

    of_kind(tree, ETHERNET)
        .filter(|name| told(tree, name, "operstate").as_deref() == Some("up"))
        .filter_map(|name| {
            let index = index_of(tree, &name)?;
            let mac_address = told(tree, &name, "address")?;
            let ip_addresses = addresses
                .iter()
                .filter(|address| address.interface == index)
                .map(|address| IpAddress {
                    family: if address.ip.is_ipv4() {
                        IpFamily::Ipv4
                    } else {
                        IpFamily::Ipv6
                    },
                    address: address.ip.to_string(),
                    is_link_local: address.is_link_local,
                })
                .collect::<Vec<_>>();

            (!ip_addresses.is_empty()).then_some((
                name,
                NetworkInterface {
                    mac_address,
                    ip_addresses,
                },
            ))
        })
        .collect()
}

pub fn can_interfaces(tree: &Tree, kernel: &dyn Kernel) -> BTreeMap<String, CanInterface> {
    let bitrates = kernel.can_bitrates();

    of_kind(tree, CAN)
        .filter(|name| {
            tree.hex(format!("{INTERFACES}/{name}/flags"))
                .is_some_and(|flags| flags & IS_UP != 0)
        })
        .map(|name| {
            let bitrate = index_of(tree, &name).and_then(|index| bitrates.get(&index));
            let interface = CanInterface {
                tx_queue_len: tree
                    .number(format!("{INTERFACES}/{name}/tx_queue_len"))
                    .unwrap_or_default(),
                bitrate: bitrate.map_or(BITRATE_NOT_TOLD, |bitrate| i64::from(*bitrate)),
                driver: tree
                    .name_linked_to(format!("{INTERFACES}/{name}/device/driver"))
                    .unwrap_or_else(|| "unknown".to_owned()),
            };

            (name, interface)
        })
        .collect()
}

pub fn index_of(tree: &Tree, name: &str) -> Option<u32> {
    told(tree, name, "ifindex")?.parse().ok()
}

fn of_kind(tree: &Tree, kind: u32) -> impl Iterator<Item = String> {
    tree.names(INTERFACES)
        .into_iter()
        .filter(move |name| tree.number(format!("{INTERFACES}/{name}/type")) == Some(kind))
}

fn told(tree: &Tree, name: &str, what: &str) -> Option<String> {
    tree.line(format!("{INTERFACES}/{name}/{what}"))
}
