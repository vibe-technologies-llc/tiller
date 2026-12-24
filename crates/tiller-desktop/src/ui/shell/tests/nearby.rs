use std::net::IpAddr;

use tiller_client::{Announced, Credential, Nearby, Relocation, Stranger};
use tiller_link::Address;

use super::{
    roads::Road,
    server::{KEY, NETWORK_CARD},
    *,
};
use crate::{
    lookout::{
        Sighting,
        pretend::{Air, Network},
    },
    vault::{Entry, Vault as _},
};

const NOBODY: &str = "192.0.2.1";
const UUID: &str = "4f2a9c";
const NAME: &str = "Voron";
const LOOK_OVER: [&str; 3] = [
    "tiller.access.prove_identity",
    "machine.system_info",
    "printer.info",
];

struct Gone {
    old: Road,
    new: Road,
}

impl Gone {
    fn from(server: &Server) -> Self {
        let mut old = Road::at_home(server);

        old.go_away();

        Self {
            old,
            new: Road::at_home(server),
        }
    }

    fn saved_as(
        &self,
        cx: &mut TestAppContext,
        has_key: bool,
        more: &str,
        identity: &str,
    ) -> Bench {
        let folder = test_folder::that_outlives_the_app(cx);
        let vault = Pretend::default();
        let address = self.old.address();

        fs::write(
            folder.path().join("desktop.toml"),
            format!(
                "version = 8\n[[printers]]\nname = \"{NAME}\"\naddress = \"{address}\"\n\
                 has_key = {has_key}\n{more}\n\
                 likeness = {{ hostname = \"shed\", hardware = [\"{NETWORK_CARD}\"]{identity} }}\n"
            ),
        )
        .unwrap();

        cx.executor().allow_parking();
        cx.update(prepare);

        if has_key {
            let secret = Credential::ApiKey(KEY.to_owned()).to_be_kept().unwrap();

            cx.update(|cx| vault.write(&Entry::key_of(&address), NAME, secret, cx))
                .detach();
        }

        Bench::start(cx, folder, vault)
    }

    fn whose_address_went_to(stranger: &Server, ours: &Server) -> Self {
        Self {
            old: Road::at_home(stranger),
            new: Road::at_home(ours),
        }
    }

    fn known(&self, cx: &mut TestAppContext, has_key: bool) -> Bench {
        self.saved_as(cx, has_key, &format!("uuid = \"{UUID}\""), "")
    }

    fn is_offered(&self, network: &Air, bench: &mut Bench) {
        announces(network, "Tiller @ shed", &self.new.address());
        bench.until("the new address is offered", |bench| {
            bench.shows(Relocation::USE_IT)
        });
    }
}

fn announced(name: &str, address: &Address) -> Announced {
    Announced {
        id: format!("{name}._moonraker._tcp.local."),
        name: name.to_owned(),
        addresses: vec![address.host().parse::<IpAddr>().unwrap()],
        port: address.port(),
        route_prefix: String::new(),
        uuid: UUID.to_owned(),
    }
}

fn announces(network: &Air, name: &str, address: &Address) {
    network.says(Sighting::Appears(announced(name, address)));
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

    network.says(Sighting::Leaves(
        "Moonraker @ attic._moonraker._tcp.local.".to_owned(),
    ));
    bench.until("the one that left is not offered", |bench| {
        !bench.shows("Add Moonraker @ attic")
    });

    bench.click("Add Tiller @ shed");
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert_eq!(bench.printers(), ["shed"]);
    assert_eq!(network.listeners(), 0);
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

#[gpui::test]
fn a_printer_that_moved_is_offered_and_after_a_press_followed_with_its_key(
    cx: &mut TestAppContext,
) {
    let network = cx.update(Network::pretend);
    let server = Server::that_forces_logins();
    let moved = Gone::from(&server);
    let mut bench = moved.known(cx, true);

    moved.is_offered(&network, &mut bench);

    assert!(bench.shows("moved"));
    assert!(bench.saved().contains(&moved.old.address().to_string()));
    assert_eq!(server.everything_heard(), Vec::<String>::new());

    bench.click(Relocation::USE_IT);
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    let saved = bench.saved();

    assert!(saved.contains(&moved.new.address().to_string()), "{saved}");
    assert!(!saved.contains(&moved.old.address().to_string()), "{saved}");
    assert!(saved.contains("has_key = true"), "{saved}");
    assert!(!bench.shows("moved"));
    assert_eq!(network.listeners(), 0);

    let mut bench = bench.restart();

    bench.until("the key is found under the new address", |bench| {
        bench.phase() == Some(Phase::Live)
    });
}

#[gpui::test]
fn another_device_with_the_same_uuid_gets_no_key_and_changes_nothing(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let impostor = Server::start("ready", "standby");

    impostor.has_another_network_card();

    let moved = Gone::from(&impostor);
    let mut bench = moved.known(cx, true);

    moved.is_offered(&network, &mut bench);
    bench.click(Relocation::USE_IT);
    bench.until("the person is told", |bench| {
        bench
            .notices()
            .iter()
            .any(|notice| notice.contains("does not look like Voron"))
    });

    assert!(bench.saved().contains(&moved.old.address().to_string()));
    assert_eq!(impostor.everything_heard(), LOOK_OVER);
}

#[gpui::test]
fn a_stranger_at_the_address_gets_nothing_until_a_press_says_it_is_the_same_printer(
    cx: &mut TestAppContext,
) {
    let _network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");

    server.has_another_network_card();

    let there = Gone::whose_address_went_to(&server, &server);
    let mut bench = there.known(cx, true);

    bench.until("the person is told", |bench| bench.shows("stranger"));
    bench.click("emergency-stop");
    bench.until("the stop is said not to be sent", |bench| {
        !bench.notices().is_empty()
    });

    let saved = bench.saved();

    assert!(!bench.shows("banner"));
    assert!(saved.contains(NETWORK_CARD), "{saved}");
    assert!(
        server
            .everything_heard()
            .iter()
            .all(|heard| { LOOK_OVER.contains(&heard.as_str()) })
    );

    bench.click(Stranger::IT_IS_THE_SAME);
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    let saved = bench.saved();

    assert!(!bench.shows("stranger"));
    assert!(!saved.contains(NETWORK_CARD), "{saved}");
    assert!(saved.contains("dc:a6:32:00:00:09"), "{saved}");

    let mut bench = bench.restart();

    bench.until("it is known from now on", |bench| {
        bench.phase() == Some(Phase::Live)
    });
}

#[gpui::test]
fn a_printer_whose_address_went_to_a_stranger_is_looked_for_and_offered_where_it_is(
    cx: &mut TestAppContext,
) {
    let network = cx.update(Network::pretend);
    let stranger = Server::start("ready", "standby");
    let ours = Server::start("ready", "standby");

    stranger.has_another_network_card();

    let moved = Gone::whose_address_went_to(&stranger, &ours);
    let mut bench = moved.known(cx, false);

    bench.until("the person is told", |bench| bench.shows("stranger"));
    bench.click(Stranger::LOOK_FOR_IT);

    assert!(bench.shows("found"));

    bench.press("escape");
    moved.is_offered(&network, &mut bench);

    assert!(!bench.shows(Stranger::LOOK_FOR_IT));

    bench.click(Relocation::USE_IT);
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert!(!bench.shows("stranger"));
    assert!(bench.saved().contains(&moved.new.address().to_string()));
}

#[gpui::test]
fn the_uuid_of_a_stranger_at_the_address_is_not_taken_for_the_printers(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");

    server.has_another_network_card();

    let there = Gone::whose_address_went_to(&server, &server);
    let mut bench = there.saved_as(cx, false, "", "");

    bench.until("the person is told", |bench| bench.shows("stranger"));
    announces(&network, "Tiller @ ender", &there.old.address());
    bench.click(Stranger::LOOK_FOR_IT);
    bench.until("it is announced", |bench| bench.shows("Add Tiller @ ender"));

    assert!(!bench.saved().contains("uuid"));
}

#[gpui::test]
fn a_new_address_turned_down_is_not_offered_again(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");
    let moved = Gone::from(&server);
    let mut bench = moved.known(cx, false);

    moved.is_offered(&network, &mut bench);
    bench.click(Relocation::KEEP_THE_OLD);

    assert!(!bench.shows("moved"));

    let saved = bench.saved();

    assert!(saved.contains("declined_move"), "{saved}");
    assert!(saved.contains(&format!("address = \"{}\"", moved.old.address())));

    let mut bench = bench.restart();

    bench.until("it is looked for again", |_| network.listeners() == 1);

    assert!(!bench.shows("moved"));
    assert_eq!(server.everything_heard(), Vec::<String>::new());
}

#[gpui::test]
fn the_list_of_found_printers_offers_the_new_address_of_a_saved_one(cx: &mut TestAppContext) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");
    let moved = Gone::from(&server);
    let mut bench = moved.known(cx, false);

    moved.is_offered(&network, &mut bench);
    bench.click("Printers");
    bench.click("Add a printer");
    bench.until("the line says which printer it is", |bench| {
        bench.shows("Use that address for Voron")
    });

    assert!(!bench.shows("Add Tiller @ shed"));

    bench.click("Use that address for Voron");
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert_eq!(bench.printers(), [NAME]);
    assert!(bench.saved().contains(&moved.new.address().to_string()));
}

#[gpui::test]
fn a_printer_saved_before_learns_its_uuid_from_an_announcement_at_its_address(
    cx: &mut TestAppContext,
) {
    let network = cx.update(Network::pretend);
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    assert!(!bench.saved().contains("uuid"));

    announces(&network, "Tiller @ shed", &server.address());
    bench.click("Printers");
    bench.click("Add a printer");
    bench.until("it is remembered", |bench| {
        bench.saved().contains(&format!("uuid = \"{UUID}\""))
    });
}

#[test]
fn an_empty_network_is_told_from_one_still_looked_at() {
    assert_eq!(Nearby::words(0, false), Some(Nearby::LOOKING));
    assert_eq!(Nearby::words(0, true), Some(Nearby::NOTHING_YET));
    assert_eq!(Nearby::words(1, false), None);
}

#[gpui::test]
fn the_same_uuid_name_and_network_card_cannot_move_a_printer_that_has_signed_before(
    cx: &mut TestAppContext,
) {
    let network = cx.update(Network::pretend);
    let impostor = Server::start("ready", "standby");
    let moved = Gone::from(&impostor);
    let mut bench = moved.saved_as(
        cx,
        true,
        &format!("uuid = \"{UUID}\""),
        ", public_key = \"known\"",
    );

    moved.is_offered(&network, &mut bench);
    bench.click(Relocation::USE_IT);
    bench.until("the person is told", |bench| {
        bench
            .notices()
            .iter()
            .any(|notice| notice.contains("does not look like Voron"))
    });

    let saved = bench.saved();

    assert!(saved.contains(&moved.old.address().to_string()));
    assert!(saved.contains("public_key = \"known\""));
    assert_eq!(impostor.everything_heard(), LOOK_OVER);
}
