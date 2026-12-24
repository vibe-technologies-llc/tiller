use std::net::IpAddr;

use async_channel::Sender;
use tiller_client::{Announced, Nearby};
use tiller_link::Address;

use super::*;
use crate::lookout::{Sighting, pretend::Network};

const NOBODY: &str = "192.0.2.1";

fn announced(name: &str, address: &Address) -> Announced {
    Announced {
        id: format!("{name}._moonraker._tcp.local."),
        name: name.to_owned(),
        addresses: vec![address.host().parse::<IpAddr>().unwrap()],
        port: address.port(),
        route_prefix: String::new(),
    }
}

fn announces(network: &Sender<Sighting>, name: &str, address: &Address) {
    let sighting = Sighting::Appears(announced(name, address));

    network.send_blocking(sighting).unwrap();
}

#[gpui::test]
fn a_printer_found_on_the_network_is_added_without_an_address_typed(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");
    let mut bench = Bench::open(cx, &[]);

    announces(&network, "Tiller @ shed", &server.address());
    announces(&network, "Moonraker @ attic", &NOBODY.parse().unwrap());

    bench.until("both are offered", |bench| {
        bench.shows("Add Tiller @ shed") && bench.shows("Add Moonraker @ attic")
    });

    assert_eq!(server.everything_heard(), Vec::<String>::new());

    network
        .send_blocking(Sighting::Leaves(
            "Moonraker @ attic._moonraker._tcp.local.".to_owned(),
        ))
        .unwrap();
    bench.until("the one that left is not offered", |bench| {
        !bench.shows("Add Moonraker @ attic")
    });

    bench.click("Add Tiller @ shed");
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert_eq!(bench.printers(), ["shed"]);
    assert_eq!(network.receiver_count(), 1);
}

#[gpui::test]
fn a_printer_that_is_added_already_says_so_and_cannot_be_added_again(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    announces(&network, "Tiller @ shed", &server.address());

    assert!(!bench.shows("Add Tiller @ shed"));

    bench.click("Printers");
    bench.click("Add a printer");
    bench.until("it is shown", |bench| bench.shows("Add Tiller @ shed"));
    bench.click("Add Tiller @ shed");

    assert!(bench.shows("Address"));
    assert_eq!(bench.printers(), ["Printer 0"]);
}

#[gpui::test]
fn without_a_way_to_look_an_address_is_typed_as_ever(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::open(cx, &[]);

    assert!(bench.shows("found"));

    cx.update(|cx| cx.set_global(Network::Closed));

    let mut bench = bench.restart();

    assert!(!bench.shows("found"));

    bench.window.simulate_input(&server.address().to_string());
    bench.press("enter");
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });
}

#[test]
fn an_empty_network_is_told_from_one_still_looked_at() {
    assert_eq!(Nearby::words(0, false), Some(Nearby::LOOKING));
    assert_eq!(Nearby::words(0, true), Some(Nearby::NOTHING_YET));
    assert_eq!(Nearby::words(1, false), None);
}
