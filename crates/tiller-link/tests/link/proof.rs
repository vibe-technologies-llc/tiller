use std::time::Duration;

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer as _, SigningKey};
use serde_json::{Value, json};
use tiller_client::{Credential, Likeness, Place, Relocation, SessionOptions, Staying, TheKey};
use tiller_link::{Link, LinkOptions, LookOver, Timing};
use tiller_protocol::calls::{access::ProveIdentity, server::ClientKind};

use crate::{
    held_port::HeldPort,
    pretend::{
        Client, HARDWARE, HOSTNAME, NEVER, PATIENCE, PretendServer, is_live, is_waiting, quick,
        until,
    },
};

const METHOD: &str = "tiller.access.prove_identity";
const KEY: &str = "only-for-our-printer";
const OTHER: &str = "dc:a6:32:00:00:09";
const OURS: u8 = 8;
const REPLACEMENT: u8 = 9;

fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn public_key(seed: u8) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(signing_key(seed).verifying_key().as_bytes())
}

fn signed(asked: &ProveIdentity, seed: u8) -> Value {
    let signature = signing_key(seed).sign(&asked.message().unwrap());

    json!({"public_key":public_key(seed), "signature":BASE64_URL_SAFE_NO_PAD.encode(signature.to_bytes())})
}

fn known() -> Likeness {
    Likeness {
        hostname: Some(HOSTNAME.to_owned()),
        hardware: [HARDWARE.to_owned()].into(),
        public_key: Some(public_key(OURS)),
        needs_no_key: false,
    }
}

fn options(port: u16) -> LinkOptions {
    let mut session = SessionOptions::new("test", "0", ClientKind::Desktop);

    session.learns_the_ways = true;
    session.credential = Some(Credential::ApiKey(KEY.to_owned()));

    LinkOptions {
        likeness: Some(known()),
        timing: Timing {
            first_wait: NEVER,
            longest_wait: NEVER,
            ..quick()
        },
        ..LinkOptions::new(format!("127.0.0.1:{port}").parse().unwrap(), session)
    }
}

async fn challenge(client: &mut Client) -> (Value, ProveIdentity) {
    let request = client.next_request().await;

    assert_eq!(request["method"], METHOD);

    (
        request["id"].clone(),
        serde_json::from_value(request["params"].clone()).unwrap(),
    )
}

async fn prove(client: &mut Client, seed: u8) {
    let (id, asked) = challenge(client).await;

    client
        .say(&json!({"jsonrpc":"2.0", "id":id, "result":signed(&asked, seed)}))
        .await;
}

async fn only_looked(client: &mut Client) {
    assert_eq!(
        client.methods_until_closed().await,
        [METHOD, "machine.system_info", "printer.info"]
    );
    assert!(!client.frames.join("").contains(KEY));
}

#[derive(Clone, Copy)]
enum Copying {
    WrongKey,
    Missing,
    Silent,
    Replay,
}

#[tokio::test]
async fn copies_of_everything_public_get_no_key_password_or_refresh_token() {
    let server = PretendServer::start().await;
    let mut previous = ProveIdentity::new([1; 32]);

    for credential in [
        Credential::ApiKey(KEY.to_owned()),
        Credential::Password {
            username: "ada".to_owned(),
            password: KEY.to_owned(),
        },
        Credential::RefreshToken {
            username: "ada".to_owned(),
            token: KEY.to_owned(),
        },
    ] {
        for copying in [
            Copying::WrongKey,
            Copying::Missing,
            Copying::Silent,
            Copying::Replay,
        ] {
            let mut options = options(server.port);

            options.session.credential = Some(credential.clone());

            if matches!(copying, Copying::Silent) {
                options.timing.home_answers_within = Duration::from_millis(100);
            }

            let (link, updates) = Link::start(options).unwrap();
            let mut copy = server.accept().await;

            let (id, asked) = challenge(&mut copy).await;

            assert_ne!(asked, previous);

            copy.answer_until("printer.info").await;

            let mut proof = signed(&previous, OURS);

            match copying {
                Copying::WrongKey => {
                    proof["signature"] = signed(&asked, REPLACEMENT)["signature"].take();
                    copy.say(&json!({"jsonrpc":"2.0","id":id,"result":proof})).await;
                }

                Copying::Missing => copy.say(&json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}})).await,
                Copying::Silent => {},
                Copying::Replay => copy.say(&json!({"jsonrpc":"2.0","id":id,"result":proof})).await,
            }

            until(&link, &updates, is_waiting).await;

            let standing = link.standing();
            let (_, stranger) = standing.problem().unwrap().stranger().unwrap();

            assert!(stranger.proof_failed);
            assert!(stranger.seen.public_key.is_none());
            assert_eq!(link.likeness(), Some(known()));
            assert!(link.emergency_stop().is_err());

            only_looked(&mut copy).await;
            previous = asked;
        }
    }
}

#[tokio::test]
async fn the_first_meeting_and_an_older_likeness_learn_only_after_getting_in() {
    let server = PretendServer::start().await;
    let older = Likeness::from_what_was_kept(r#"{"hostname":"voron"}"#);

    for before in [None, older] {
        let mut options = options(server.port);

        options.likeness.clone_from(&before);

        let (link, updates) = Link::start(options).unwrap();
        let mut client = server.accept().await;

        if before.is_none() {
            client.answer_until("server.connection.identify").await;
        }

        prove(&mut client, OURS).await;

        if before.is_some() {
            client.answer_until("server.connection.identify").await;
        }

        let info = client.next_request().await;

        assert_eq!(info["method"], "server.info");
        assert_eq!(link.likeness(), before);

        client.answer(&info).await;
        until(&link, &updates, |link| {
            link.likeness()
                .is_some_and(|known| known.public_key.is_some())
        })
        .await;
        client.answer_until("machine.system_info").await;
        until(&link, &updates, |link| link.likeness() == Some(known())).await;

        let kept = link.likeness().unwrap().to_be_kept().unwrap();
        let mut next = self::options(server.port);

        next.likeness = Likeness::from_what_was_kept(&kept);

        let (again, updates) = Link::start(next).unwrap();
        let mut copy = server.accept().await;

        copy.answer_until("printer.info").await;
        until(&again, &updates, is_waiting).await;
        only_looked(&mut copy).await;
    }
}

#[tokio::test]
async fn an_older_printer_which_needs_a_login_has_to_match_after_it() {
    for hardware in [HARDWARE, OTHER] {
        let server = PretendServer::start().await.with_the_network_card(hardware);
        let mut options = options(server.port);
        let older = Likeness {
            public_key: None,
            ..known()
        };

        options.likeness = Some(older.clone());

        let (link, updates) = Link::start(options).unwrap();
        let mut client = server.accept().await;

        prove(&mut client, OURS).await;
        client.refuse_twice_for_want_of_a_key().await;
        client.refuse_twice_for_want_of_a_key().await;
        client.answer_until("machine.system_info").await;

        if hardware == HARDWARE {
            until(&link, &updates, |link| link.likeness() == Some(known())).await;
        } else {
            until(&link, &updates, is_waiting).await;

            assert_eq!(link.likeness(), Some(older));
        }
    }
}

#[tokio::test]
async fn a_move_and_a_change_of_cards_are_decided_by_the_signature_alone() {
    let server = PretendServer::start().await.with_the_network_card(OTHER);

    for seed in [REPLACEMENT, OURS] {
        let looking = LookOver::start(options(server.port).address, known(), PATIENCE).unwrap();
        let mut client = server.accept().await;

        prove(&mut client, seed).await;

        if seed != OURS {
            client.answer_until("printer.info").await;
        }

        let seen = looking.finish().await.unwrap();
        let decision = Relocation::judge(seen.verdict, seen.is_proven, true, true);

        assert_eq!(
            decision,
            if seed == OURS {
                Ok(TheKey::AtOnce)
            } else {
                Err(Staying::AnotherPrinter)
            }
        );
    }

    let mut options = options(server.port);

    options.likeness.as_mut().unwrap().hostname = Some("old-name".to_owned());

    let (link, updates) = Link::start(options).unwrap();
    let mut client = server.accept().await;

    prove(&mut client, OURS).await;
    client.answer_until("machine.system_info").await;
    client.answer_until("machine.system_info").await;
    until(&link, &updates, |link| {
        link.likeness().unwrap().hardware.contains(OTHER)
    })
    .await;

    assert!(client.frames.join("").contains(KEY));
    assert_eq!(link.likeness().unwrap().public_key, known().public_key);
    assert_eq!(link.likeness().unwrap().hostname, known().hostname);
}

#[tokio::test]
async fn only_a_press_takes_a_reinstalled_printers_key() {
    let server = PretendServer::start().await;
    let (link, updates) = Link::start(options(server.port)).unwrap();
    let mut client = server.accept().await;

    prove(&mut client, REPLACEMENT).await;
    client.answer_until("printer.info").await;
    until(&link, &updates, is_waiting).await;
    only_looked(&mut client).await;

    let standing = link.standing();
    let (_, stranger) = standing.problem().unwrap().stranger().unwrap();

    assert!(
        stranger
            .words("Voron", "home")
            .contains("different signing key")
    );
    assert_eq!(link.likeness(), Some(known()));
    assert_eq!(stranger.seen.public_key, Some(public_key(REPLACEMENT)));

    link.take_likeness(stranger.seen.clone());

    let mut next = server.accept().await;

    prove(&mut next, REPLACEMENT).await;
    next.answer_until("server.gcode_store").await;
    until(&link, &updates, is_live).await;

    assert!(next.frames.join("").contains(KEY));
    assert_eq!(
        link.likeness().unwrap().public_key,
        Some(public_key(REPLACEMENT))
    );
}

#[tokio::test]
async fn neither_the_tunnel_nor_home_again_can_replace_a_key() {
    let port = HeldPort::take();
    let away = PretendServer::start().await;
    let mut options = options(port.number);

    options.away = Some(self::options(away.port).address);
    options.timing.look_home_first = NEVER;

    let (link, updates) = Link::start(options).unwrap();
    let mut copy = away.accept().await;

    copy.answer_until("printer.info").await;
    until(&link, &updates, is_waiting).await;
    only_looked(&mut copy).await;
    link.check_now();

    let mut tunnel = away.accept().await;

    prove(&mut tunnel, OURS).await;
    tunnel.answer_until("server.gcode_store").await;
    until(&link, &updates, is_live).await;

    let home = PretendServer::start_at(&port).await;

    link.check_now();

    let mut copy = home.accept().await;

    copy.answer_until("printer.info").await;
    only_looked(&mut copy).await;

    assert_eq!(link.standing().place(), Some(Place::Away));
    assert_eq!(link.likeness().unwrap().public_key, known().public_key);

    link.check_now();

    let mut real = home.accept().await;

    prove(&mut real, OURS).await;
    real.answer_until("server.gcode_store").await;
    until(&link, &updates, |link| {
        is_live(link) && link.standing().place() == Some(Place::Home)
    })
    .await;
}

#[tokio::test]
async fn going_back_to_moonraker_needs_the_press_too() {
    let server = PretendServer::start().await;
    let (link, updates) = Link::start(options(server.port)).unwrap();
    let mut stock = server.accept().await;

    stock.answer_until("printer.info").await;
    until(&link, &updates, is_waiting).await;
    only_looked(&mut stock).await;

    let standing = link.standing();
    let (_, stranger) = standing.problem().unwrap().stranger().unwrap();

    assert!(stranger.words("Voron", "home").contains("could not prove"));
    assert_eq!(link.likeness(), Some(known()));

    link.take_likeness(stranger.seen.clone());

    let next = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    assert!(next.frames.join("").contains(KEY));
    assert!(link.likeness().unwrap().public_key.is_none());
}

#[tokio::test]
async fn the_first_proof_can_arrive_after_the_printer_was_read() {
    let server = PretendServer::start().await;
    let mut options = options(server.port);

    options.likeness = None;

    let (link, updates) = Link::start(options).unwrap();
    let mut client = server.accept().await;

    client.answer_until("server.connection.identify").await;

    let (id, asked) = challenge(&mut client).await;

    client.answer_until("server.gcode_store").await;
    until(&link, &updates, |link| link.likeness().is_some()).await;

    assert!(link.likeness().unwrap().public_key.is_none());

    client
        .say(&json!({"jsonrpc":"2.0", "id":id, "result":signed(&asked, OURS)}))
        .await;
    until(&link, &updates, |link| link.likeness() == Some(known())).await;
}
