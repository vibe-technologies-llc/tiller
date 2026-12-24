use std::{
    collections::{BTreeMap, BTreeSet},
    net::{IpAddr, SocketAddr},
};

use crate::{natural::by_name, readable::readable};

const LONGEST_NAME: usize = 64;
const LONGEST_UUID: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Announced {
    pub id: String,
    pub name: String,
    pub addresses: Vec<IpAddr>,
    pub port: u16,
    pub route_prefix: String,
    pub uuid: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearbyPrinter {
    pub name: String,
    pub address: String,
    pub uuid: Option<String>,
    pub sockets: BTreeSet<SocketAddr>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nearby(BTreeMap<String, NearbyPrinter>);

impl NearbyPrinter {
    fn of(announced: &Announced) -> Option<Self> {
        if !announced.route_prefix.is_empty() || announced.port == 0 {
            return None;
        }

        let address = match best_of(&announced.addresses)? {
            IpAddr::V4(address) => format!("{address}:{}", announced.port),
            IpAddr::V6(address) => format!("[{address}]:{}", announced.port),
        };
        let name = readable(&announced.name, LONGEST_NAME);

        Some(Self {
            name: if name.is_empty() {
                address.clone()
            } else {
                name
            },
            address,
            uuid: told_apart_by(&announced.uuid),
            sockets: announced
                .addresses
                .iter()
                .map(|address| SocketAddr::new(*address, announced.port))
                .collect(),
        })
    }
}

impl Nearby {
    pub const HEADLINE: &str = "Found on this network";
    pub const LOOKING: &str = "Looking for printers on this network";
    pub const NOTHING_YET: &str =
        "No printer has announced itself yet. Not every one does: type its address below.";
    pub const ADD: &str = "Add";
    pub const IS_ADDED: &str = "Added already";
    pub const MOST: usize = 24;

    pub fn add(name: &str) -> String {
        format!("{} {name}", Self::ADD)
    }

    pub fn words(found: usize, has_looked_a_while: bool) -> Option<&'static str> {
        match (found, has_looked_a_while) {
            (0, false) => Some(Self::LOOKING),
            (0, true) => Some(Self::NOTHING_YET),
            _ => None,
        }
    }

    pub fn appears(&mut self, announced: &Announced) {
        match NearbyPrinter::of(announced) {
            Some(printer) if self.0.len() < Self::MOST || self.0.contains_key(&announced.id) => {
                self.0.insert(announced.id.clone(), printer);
            }

            Some(_) => {}
            None => self.leaves(&announced.id),
        }
    }

    pub fn leaves(&mut self, id: &str) {
        self.0.remove(id);
    }

    pub fn uuid_at(&self, socket: SocketAddr) -> Option<&str> {
        let mut there = self
            .0
            .values()
            .filter(|printer| printer.sockets.contains(&socket))
            .filter_map(|printer| printer.uuid.as_deref());

        let first = there.next()?;

        there.all(|other| other == first).then_some(first)
    }

    pub fn moved(&self, uuid: &str, from: SocketAddr) -> Option<&NearbyPrinter> {
        let same = || {
            self.0
                .values()
                .filter(|printer| printer.uuid.as_deref() == Some(uuid))
        };

        if same().any(|printer| printer.sockets.contains(&from)) {
            return None;
        }

        same().min_by(|one, other| by_name(&one.address, &other.address))
    }

    pub fn printers(&self) -> Vec<&NearbyPrinter> {
        let mut printers = self.0.values().collect::<Vec<_>>();

        printers.sort_by(|one, other| {
            by_name(&one.name, &other.name).then_with(|| by_name(&one.address, &other.address))
        });

        let mut listed: Vec<&NearbyPrinter> = Vec::with_capacity(printers.len());

        for printer in printers {
            if listed.iter().all(|known| known.address != printer.address) {
                listed.push(printer);
            }
        }

        listed
    }
}

fn told_apart_by(uuid: &str) -> Option<String> {
    let is_plain = uuid
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');

    (is_plain && (1..=LONGEST_UUID).contains(&uuid.len())).then(|| uuid.to_owned())
}

fn best_of(addresses: &[IpAddr]) -> Option<IpAddr> {
    addresses
        .iter()
        .filter_map(|address| Some((rank(address)?, *address)))
        .min()
        .map(|(_, address)| address)
}

fn rank(address: &IpAddr) -> Option<u8> {
    match address {
        IpAddr::V4(address) if address.is_private() => Some(0),

        IpAddr::V4(address) => {
            let leads_to_one_computer =
                !address.is_unspecified() && !address.is_multicast() && !address.is_broadcast();

            leads_to_one_computer.then_some(if address.is_link_local() { 3 } else { 1 })
        }

        IpAddr::V6(address) => {
            let leads_to_one_computer = !address.is_unspecified()
                && !address.is_multicast()
                && !address.is_unicast_link_local();

            leads_to_one_computer.then_some(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn announced(name: &str, addresses: &[&str]) -> Announced {
        Announced {
            id: format!("{name}._moonraker._tcp.local."),
            name: name.to_owned(),
            addresses: addresses
                .iter()
                .map(|address| address.parse().unwrap())
                .collect(),
            port: 7125,
            route_prefix: String::new(),
            uuid: String::new(),
        }
    }

    fn nearby(announced: &[Announced]) -> Nearby {
        let mut nearby = Nearby::default();

        for announced in announced {
            nearby.appears(announced);
        }

        nearby
    }

    fn told(nearby: &Nearby) -> Vec<(&str, &str)> {
        nearby
            .printers()
            .into_iter()
            .map(|printer| (printer.name.as_str(), printer.address.as_str()))
            .collect()
    }

    #[test]
    fn printers_are_listed_by_name_with_the_address_an_app_can_use() {
        let mut nearby = nearby(&[
            announced("Tiller @ voron 10", &["fe80::1", "fd00::7", "192.168.1.10"]),
            announced("Moonraker @ ender", &["fe80::2", "fd00::8"]),
            announced("tiller @ voron 2", &["169.254.1.1", "10.0.0.2"]),
        ]);

        assert_eq!(
            told(&nearby),
            [
                ("Moonraker @ ender", "[fd00::8]:7125"),
                ("tiller @ voron 2", "10.0.0.2:7125"),
                ("Tiller @ voron 10", "192.168.1.10:7125"),
            ]
        );

        nearby.leaves("Moonraker @ ender._moonraker._tcp.local.");

        assert_eq!(nearby.printers().len(), 2);
    }

    #[test]
    fn one_that_cannot_be_reached_as_announced_is_not_offered() {
        let behind_a_path = Announced {
            route_prefix: "/../voron".to_owned(),
            ..announced("path", &["192.168.1.2"])
        };
        let without_a_port = Announced {
            port: 0,
            ..announced("port", &["192.168.1.3"])
        };

        let nearby = nearby(&[
            behind_a_path,
            without_a_port,
            announced("nowhere", &[]),
            announced("everywhere", &["0.0.0.0", "::", "224.0.0.1", "fe80::1"]),
        ]);

        assert_eq!(told(&nearby), []);
    }

    fn with_uuid(uuid: &str, name: &str, addresses: &[&str]) -> Announced {
        Announced {
            uuid: uuid.to_owned(),
            ..announced(name, addresses)
        }
    }

    fn socket(address: &str) -> SocketAddr {
        address.parse().unwrap()
    }

    #[test]
    fn a_uuid_announced_elsewhere_alone_is_a_printer_that_moved() {
        let elsewhere = nearby(&[with_uuid("abc", "voron", &["192.168.1.40"])]);
        let still_there_too = nearby(&[
            with_uuid("abc", "voron", &["192.168.1.40", "192.168.1.20"]),
            with_uuid("abc", "clone", &["192.168.1.41"]),
        ]);
        let from = socket("192.168.1.20:7125");

        assert_eq!(
            elsewhere.moved("abc", from).map(|found| &*found.address),
            Some("192.168.1.40:7125")
        );
        assert_eq!(elsewhere.moved("abd", from), None);
        assert_eq!(still_there_too.moved("abc", from), None);
        assert_eq!(still_there_too.uuid_at(from), Some("abc"));
        assert_eq!(elsewhere.uuid_at(from), None);
    }

    #[test]
    fn a_uuid_that_is_no_plain_word_is_not_kept() {
        let long = "a".repeat(LONGEST_UUID + 1);

        for uuid in ["", "a b", "a\n", long.as_str()] {
            let nearby = nearby(&[with_uuid(uuid, "voron", &["192.168.1.2"])]);

            assert_eq!(nearby.printers()[0].uuid, None, "{uuid:?}");
        }
    }

    #[test]
    fn a_name_is_an_outsiders_text() {
        let long = "x".repeat(300);

        for (name, shown) in [
            ("<b>Voron</b>\u{202e}\n\t 2", "<b>Voron</b> 2"),
            ("../../etc", "../../etc"),
            ("\u{200b}\u{7}", "192.168.1.2:7125"),
            (long.as_str(), &long[..LONGEST_NAME]),
        ] {
            let nearby = nearby(&[announced(name, &["192.168.1.2"])]);

            assert_eq!(nearby.printers()[0].name, shown);
        }
    }

    #[test]
    fn a_flood_of_names_has_an_end_and_one_address_is_listed_once() {
        let mut nearby = Nearby::default();

        for number in 0..1000 {
            nearby.appears(&announced(
                &format!("Printer {number}"),
                &[&format!("10.0.{}.{}", number / 250, number % 250 + 1)],
            ));
        }

        assert_eq!(nearby.printers().len(), Nearby::MOST);

        nearby.appears(&announced("Printer 1", &["10.0.0.1"]));

        assert_eq!(nearby.printers().len(), Nearby::MOST - 1);
    }
}
