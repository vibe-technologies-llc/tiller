use std::{collections::BTreeSet, time::Duration};

use tiller_client::{Credential, Likeness, SessionError, SessionOptions, SigningIn};
use tiller_link::{Link, LinkOptions, Timing, Updates};
use tiller_protocol::calls::server::ClientKind;

use crate::{
    held_port::HeldPort,
    pretend::{
        HARDWARE, HOSTNAME, NEVER, PretendServer, is_live, is_waiting, link_to, quick, until,
    },
};

const KEY: &str = "the-key-of-the-printer";
const ANOTHER_CARD: &str = "dc:a6:32:00:00:09";
const WHAT_A_STRANGER_IS_ASKED: [&str; 3] = [
    "tiller.access.prove_identity",
    "machine.system_info",
    "printer.info",
];

fn the_printer_known() -> Likeness {
    Likeness {
        hostname: Some(HOSTNAME.to_owned()),
        hardware: BTreeSet::from([HARDWARE.to_owned()]),
        public_key: None,
        needs_no_key: false,
    }
}

fn options(host: &str, port: u16) -> LinkOptions {
    let mut session = SessionOptions::new("test", "0", ClientKind::Desktop);

    session.learns_the_ways = true;
    session.credential = Some(Credential::ApiKey(KEY.to_owned()));

    LinkOptions {
        likeness: Some(the_printer_known()),
        timing: quick(),
        ..LinkOptions::new(format!("{host}:{port}").parse().unwrap(), session)
    }
}

fn link_with_a_key(port: u16) -> (Link, Updates) {
    let mut options = options("127.0.0.1", port);

    options.timing.longest_wait = Duration::from_secs(1);

    Link::start(options).unwrap()
}

fn meets_a_stranger(link: &Link) -> bool {
    is_waiting(link)
        && link
            .standing()
            .problem()
            .is_some_and(|problem| problem.stranger().is_some())
}

#[tokio::test]
async fn another_printer_at_the_only_address_gets_no_key_and_the_likeness_stays() {
    let server = PretendServer::start()
        .await
        .with_the_network_card(ANOTHER_CARD);

    let mut link_options = options("127.0.0.1", server.port);

    link_options.timing.longest_wait = NEVER;

    for host in ["127.0.0.1", "localhost"] {
        link_options.address = format!("{host}:{}", server.port).parse().unwrap();

        let (link, updates) = Link::start(link_options).unwrap();

        link_options = options("127.0.0.1", server.port);
        link_options.timing.longest_wait = NEVER;

        let mut stranger = server.accept().await;

        stranger.answer_until("printer.info").await;
        until(&link, &updates, meets_a_stranger).await;

        assert!(matches!(
            link.emergency_stop(),
            Err(SessionError::NotConnected)
        ));

        link.close();

        assert_eq!(
            stranger.methods_until_closed().await,
            WHAT_A_STRANGER_IS_ASKED
        );
        assert!(!stranger.frames.join("\n").contains(KEY));
        assert_eq!(link.likeness(), Some(the_printer_known()));
    }
}

#[tokio::test]
async fn the_right_printer_that_comes_back_is_followed_without_a_press() {
    let port = HeldPort::take();
    let another = PretendServer::start_at(&port)
        .await
        .with_the_network_card(ANOTHER_CARD);
    let (link, updates) = link_with_a_key(port.number);

    let mut stranger = another.accept().await;

    stranger.answer_until("printer.info").await;
    until(&link, &updates, meets_a_stranger).await;
    drop((stranger, another));

    let ours = PretendServer::start_at(&port).await;
    let mut client = ours.accept_and_open().await;

    until(&link, &updates, is_live).await;

    let _stop = link.emergency_stop().unwrap();

    while client.next_request().await["method"] != "printer.emergency_stop" {}

    assert!(client.frames.join("\n").contains(KEY));
}

#[tokio::test]
async fn the_press_takes_the_new_likeness_and_connects_with_the_key() {
    let server = PretendServer::start()
        .await
        .with_the_network_card(ANOTHER_CARD);
    let (link, updates) = Link::start(LinkOptions {
        timing: Timing {
            first_wait: NEVER,
            longest_wait: NEVER,
            ..quick()
        },
        ..options("127.0.0.1", server.port)
    })
    .unwrap();

    server.accept().await.answer_until("printer.info").await;
    until(&link, &updates, meets_a_stranger).await;

    let seen = link
        .standing()
        .problem()
        .and_then(|problem| problem.stranger())
        .map(|(_, stranger)| stranger.seen.clone())
        .unwrap();

    link.take_likeness(seen.clone());

    let client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    assert!(client.frames.join("\n").contains(KEY));
    assert!(seen.hardware.contains(ANOTHER_CARD));
    assert_eq!(link.likeness().unwrap().hardware, seen.hardware);
}

#[tokio::test]
async fn one_that_shows_itself_only_after_the_login_is_left_and_said_to_have_seen_the_key() {
    let server = PretendServer::start()
        .await
        .with_the_network_card(ANOTHER_CARD);
    let mut options = options("127.0.0.1", server.port);

    options.timing.longest_wait = NEVER;

    let (link, updates) = Link::start(options).unwrap();

    let mut stranger = server.accept().await;

    stranger.answer_until("tiller.access.prove_identity").await;
    stranger.refuse_twice_for_want_of_a_key().await;

    stranger.refuse_twice_for_want_of_a_key().await;

    assert!(!stranger.frames.join("\n").contains(KEY));

    stranger.answer_until("machine.system_info").await;
    until(&link, &updates, meets_a_stranger).await;

    let standing = link.standing();
    let (_, met) = standing.problem().unwrap().stranger().unwrap();

    assert!(met.was_shown_the_key);
    assert_eq!(link.likeness(), Some(the_printer_known()));
}

#[tokio::test]
async fn a_printer_whose_klipper_does_not_answer_is_known_by_its_hardware() {
    let server = PretendServer::start().await;
    let (link, updates) = Link::start(LinkOptions {
        timing: Timing {
            home_answers_within: NEVER,
            ..quick()
        },
        ..options("127.0.0.1", server.port)
    })
    .unwrap();

    let mut client = server.accept().await;

    client.answer_until("machine.system_info").await;

    let unanswered = client.next_request().await;

    assert_eq!(unanswered["method"], "printer.info");

    client.answer_until("server.gcode_store").await;
    until(&link, &updates, is_live).await;
}

#[tokio::test]
async fn a_server_that_answers_only_a_part_in_time_is_met_without_the_key_first() {
    let server = PretendServer::start().await;
    let mut options = options("127.0.0.1", server.port);

    options.timing.home_answers_within = Duration::from_millis(500);
    options.likeness = Some(Likeness {
        hardware: BTreeSet::new(),
        ..the_printer_known()
    });

    let (link, updates) = Link::start(options).unwrap();

    let mut client = server.accept().await;

    client.answer_until("machine.system_info").await;
    client.next_request().await;
    client.answer_until("server.gcode_store").await;
    until(&link, &updates, is_live).await;

    assert!(!client.frames.join("\n").contains(KEY));
}

#[tokio::test]
async fn a_printer_that_was_never_told_apart_is_met_as_ever() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept().await;

    assert_eq!(
        client.next_request().await["method"],
        "server.connection.identify"
    );
    assert_eq!(link.likeness(), None);

    drop(updates);
}

#[tokio::test]
async fn a_login_asked_for_all_of_a_sudden_is_said_to_be_new() {
    let server = PretendServer::start().await;

    for (needs_no_key, advice) in [
        (true, SigningIn::WANTED_ALL_OF_A_SUDDEN),
        (false, SigningIn::WANTED),
    ] {
        let mut options = options("127.0.0.1", server.port);

        options.session.credential = None;
        options.likeness = Some(Likeness {
            needs_no_key,
            ..the_printer_known()
        });

        let (link, updates) = Link::start(options).unwrap();

        let mut client = server.accept().await;

        client.answer_until("tiller.access.prove_identity").await;
        client.refuse_twice_for_want_of_a_key().await;
        client.refuse_twice_for_want_of_a_key().await;

        until(&link, &updates, |link| {
            link.read(tiller_client::Session::wants_a_key)
        })
        .await;

        assert_eq!(link.read(|session| session.summary().advice), advice);
    }
}
