use std::{
    collections::{BTreeMap, BTreeSet},
    net::UdpSocket,
};

use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent, instance_name_unescaped};
use tiller_client::{Announced, Nearby};
use tiller_server::{Announcing, Limits};
use tiller_sim::Arrival;
use tokio::time::timeout;

use crate::printer::{
    bench::{Bench, PATIENCE},
    host::Computer,
};

const MOONRAKER: &str = "_moonraker._tcp.local.";

fn free_port() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();

    socket.local_addr().unwrap().port()
}

async fn announced_on(port: u16, wants_it: bool) -> (Computer, Bench) {
    let (computer, host) = Computer::build(false);

    computer.write("proc/sys/kernel/hostname", "voron\n");
    computer.write("etc/machine-id", "0123456789abcdef\n");

    let bench = Bench::start_in(
        tempfile::tempdir().unwrap(),
        host.with_announcing(Announcing::OnlyThisComputer { port }),
        |config| config.server.announce = wants_it,
        Arrival::Ready,
        Limits::default(),
    )
    .await;

    (computer, bench)
}

struct Browser {
    daemon: ServiceDaemon,
    events: mdns_sd::Receiver<ServiceEvent>,
    nearby: Nearby,
    told: BTreeMap<String, BTreeMap<String, String>>,
}

impl Browser {
    fn on(port: u16) -> Self {
        let daemon = ServiceDaemon::new_with_port(port).unwrap();

        daemon.disable_interface(IfKind::All).unwrap();
        daemon.enable_interface(IfKind::LoopbackV4).unwrap();

        Self {
            events: daemon.browse(MOONRAKER).unwrap(),
            daemon,
            nearby: Nearby::default(),
            told: BTreeMap::new(),
        }
    }

    async fn finds(&mut self, printers: usize) {
        let found = timeout(PATIENCE, async {
            while self.nearby.printers().len() != printers {
                self.hears().await;
            }
        });

        assert!(
            found.await.is_ok(),
            "{printers} were never found: {:?}",
            self.nearby
        );
    }

    async fn hears(&mut self) {
        match self.events.recv_async().await.unwrap() {
            ServiceEvent::ServiceResolved(found) => {
                let told = found
                    .txt_properties
                    .iter()
                    .map(|told| (told.key().to_owned(), told.val_str().to_owned()))
                    .collect::<BTreeMap<_, _>>();

                self.nearby.appears(&Announced {
                    uuid: told["uuid"].clone(),
                    id: found.fullname.clone(),
                    name: instance_name_unescaped(&found.fullname),
                    addresses: found
                        .addresses
                        .iter()
                        .map(mdns_sd::ScopedIp::to_ip_addr)
                        .collect(),
                    port: found.port,
                    route_prefix: told["route_prefix"].clone(),
                });
                self.told.insert(found.fullname, told);
            }

            ServiceEvent::ServiceRemoved(_, fullname) => self.nearby.leaves(&fullname),
            _ => {}
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.daemon.shutdown().unwrap();
    }
}

#[tokio::test]
async fn two_printers_of_one_host_are_found_under_names_of_their_own() {
    let port = free_port();
    let mut browser = Browser::on(port);

    let ((_one_host, one), (_the_same_host, other)) = (
        announced_on(port, true).await,
        announced_on(port, true).await,
    );

    browser.finds(2).await;

    let found = browser
        .nearby
        .printers()
        .into_iter()
        .map(|printer| (printer.address.clone(), printer.name.clone()))
        .collect::<BTreeMap<_, _>>();
    let expected = [&one, &other].map(|bench| {
        (
            bench.address.to_string(),
            format!("Tiller {} @ voron", bench.address.port()),
        )
    });

    assert_eq!(found, BTreeMap::from(expected));

    let uuids = browser.told.values().map(|told| &told["uuid"]);

    assert_eq!(uuids.collect::<BTreeSet<_>>().len(), 2);

    for told in browser.told.values() {
        assert_eq!(
            told.keys().map(String::as_str).collect::<Vec<_>>(),
            ["https_port", "route_prefix", "uuid", "version"]
        );
    }

    drop(other);
    browser.finds(1).await;

    assert_eq!(
        browser.nearby.printers()[0].address,
        one.address.to_string()
    );
}

#[tokio::test]
async fn one_whose_owner_says_no_is_not_announced() {
    let port = free_port();
    let mut browser = Browser::on(port);

    let (_, silent) = announced_on(port, false).await;
    let (_, heard) = announced_on(port, true).await;

    browser.finds(1).await;

    assert_eq!(
        browser.nearby.printers()[0].address,
        heard.address.to_string()
    );
    assert_ne!(silent.address, heard.address);
}
