use std::time::Duration;

use tiller_protocol::calls::machine::{IpFamily, SystemInfo};

use crate::{Section, Session, calendar, facts::Facts, format};

const BYTES_IN_A_KILOBYTE: u64 = 1024;
const LOOPBACK: &str = "lo";
const OURS: &str = "tiller-";
const NO_VIRTUALIZATION: &str = "none";
const UNKNOWN_VIRTUALIZATION: &str = "unknown";

impl Section {
    pub fn about_the_computer(
        session: &Session,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Option<Self> {
        let computer = session.computer();
        let system = computer.system().told()?;

        let processor = [&system.cpu_info.cpu_desc, &system.cpu_info.processor]
            .into_iter()
            .find(|name| !name.is_empty());
        let memory = system
            .cpu_info
            .total_memory
            .map(|total| total.saturating_mul(BYTES_IN_A_KILOBYTE));

        let mut facts = Facts::new();

        facts.add_if("Name", session.hostname(), ToOwned::to_owned);
        facts.add_if("Model", written(&system.cpu_info.model), ToOwned::to_owned);
        facts.add_if("Processor", processor, |processor| {
            system.cpu_info.cpu_count.map_or_else(
                || processor.clone(),
                |count| format!("{processor}, {}", format::counted(count, "core")),
            )
        });
        facts.add_if("Memory", memory, format::size);
        facts.add_if("System", written(&system.distribution.name), |name| {
            with_its_version(name, system.distribution.version.trim())
        });
        facts.add_if(
            "Kernel",
            written(&system.distribution.kernel_version),
            ToOwned::to_owned,
        );
        facts.add_if("Runs inside", inside(system), |inside| inside);

        for address in addresses(system) {
            facts.add("Address", address);
        }

        facts.add_if("On since", computer.on_since(), |since| {
            calendar::day_and_time(since, session.now(), session.units().clock, &seconds_east)
        });

        Some(Self {
            title: "This computer",
            facts: facts.0,
        })
    }

    pub fn about_the_versions(session: &Session) -> Self {
        let mut facts = Facts::new();

        facts.add_if(
            "Klipper",
            session
                .host()
                .and_then(|host| written(&host.software_version)),
            ToOwned::to_owned,
        );

        if let Some(server) = session.server() {
            match server.moonraker_version.strip_prefix(OURS) {
                Some(version) => facts.add("tillerd", version),
                None => facts.add("Moonraker", server.moonraker_version.clone()),
            }
        }

        facts.add("This app", session.version());

        Self {
            title: "Versions",
            facts: facts.0,
        }
    }
}

fn with_its_version(name: &str, version: &str) -> String {
    if name.split_whitespace().any(|part| part == version) {
        name.to_owned()
    } else {
        format!("{name} {version}").trim().to_owned()
    }
}

fn written(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty())
}

fn inside(system: &SystemInfo) -> Option<String> {
    let virtualization = &system.virtualization;
    let says_something = |text: &&str| ![NO_VIRTUALIZATION, UNKNOWN_VIRTUALIZATION].contains(text);

    let kind = written(&virtualization.virt_type).filter(says_something)?;

    Some(
        match written(&virtualization.virt_identifier).filter(says_something) {
            Some(name) => format!("{name}, a {kind}"),
            None => kind.to_owned(),
        },
    )
}

fn addresses(system: &SystemInfo) -> Vec<String> {
    let mut addresses: Vec<_> = system
        .network
        .iter()
        .filter(|(interface, _)| *interface != LOOPBACK)
        .flat_map(|(interface, port)| {
            port.ip_addresses
                .iter()
                .filter(|address| !address.is_link_local)
                .map(move |address| {
                    (
                        address.family == IpFamily::Ipv6,
                        format!("{} on {interface}", address.address),
                    )
                })
        })
        .collect();

    addresses.sort();
    addresses.into_iter().map(|(_, address)| address).collect()
}
