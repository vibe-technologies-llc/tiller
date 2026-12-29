use std::{collections::BTreeSet, time::Duration};

use tiller_client::{
    CallError, CloudflarePass, Credential, Likeness, Phase, Place, SessionOptions,
};
use tiller_link::{
    Link, LinkError, LinkOptions, PassNews, SignIn, Standing, Timing, Updates, WayBack,
};
use tiller_protocol::calls::server::ClientKind;
use tokio::time::timeout;

use crate::{
    held_port::HeldPort,
    pretend::{
        HARDWARE, HOSTNAME, NEVER, PATIENCE, PretendServer, SCRIPT, is_live, is_waiting, quick,
        until,
    },
    pretend_access::PretendAccess,
};

const LAST_AT_OPENING: &str = "server.gcode_store";
const KEY: &str = "the-key-of-the-printer";

fn hasty() -> Timing {
    Timing {
        home_alone: PATIENCE,
        look_home_first: Duration::from_millis(20),
        look_home_longest: Duration::from_millis(50),
        look_around: NEVER,
        ..quick()
    }
}

fn the_printer_known() -> Likeness {
    Likeness {
        hostname: Some(HOSTNAME.to_owned()),
        hardware: BTreeSet::from([HARDWARE.to_owned()]),
        public_key: None,
        needs_no_key: false,
    }
}

fn options(home: u16, access: &PretendAccess) -> LinkOptions {
    let address = format!("127.0.0.1:{home}").parse().unwrap();
    let session = SessionOptions::new("test", "0", ClientKind::Desktop);

    LinkOptions {
        away: Some(access.address()),
        likeness: Some(the_printer_known()),
        timing: hasty(),
        ..LinkOptions::new(address, session)
    }
}

async fn a_pass(access: &PretendAccess) -> CloudflarePass {
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);

    crate::signing_in::a_person_opens(&back).await;
    timeout(PATIENCE, sign_in.finish()).await.unwrap().unwrap()
}

fn is_live_at(place: Place) -> impl Fn(&Link) -> bool {
    move |link| is_live(link) && link.standing().place() == Some(place)
}

fn problem_away(link: &Link) -> Option<String> {
    match link.standing().problem()? {
        LinkError::NowhereFound { away, .. } => Some(away.to_string()),
        _ => None,
    }
}

async fn next_pass_news(updates: &Updates) -> PassNews {
    loop {
        let news = timeout(PATIENCE, updates.next()).await.unwrap().unwrap();

        if let Some(pass) = news.pass {
            return pass;
        }
    }
}

#[tokio::test]
async fn a_home_that_takes_a_connection_and_stays_silent_does_not_hold_up_the_tunnel() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let silent = PretendServer::start().await;

    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        timing: Timing {
            home_alone: Duration::from_millis(50),
            home_answers_within: NEVER,
            ..hasty()
        },
        ..options(silent.port, &access)
    })
    .unwrap();

    let mut away = access.accept().await;

    away.answer_until(LAST_AT_OPENING).await;

    until(&link, &updates, is_live_at(Place::Away)).await;
}

#[tokio::test]
async fn home_gone_then_the_tunnel_then_home_again_and_no_command_goes_out_twice() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let token = pass.token().clone();
    let port = HeldPort::take();
    let home = PretendServer::start_at(&port).await;

    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        ..options(port.number, &access)
    })
    .unwrap();

    let mut at_home = home.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Home)).await;

    let first = link.send_typed("G28").unwrap();

    assert_eq!(at_home.next_request().await["method"], SCRIPT);

    let _stop = link.emergency_stop().unwrap();

    assert_eq!(
        at_home.next_request().await["method"],
        "printer.emergency_stop"
    );

    let said_at_home = (at_home.head.clone(), at_home.frames.join("\n"));

    drop((at_home, home));

    let mut away = access.accept().await;

    let opening_away = away.answer_until(LAST_AT_OPENING).await;

    until(&link, &updates, is_live_at(Place::Away)).await;

    assert!(matches!(first.outcome(), Some(Err(CallError::Lost))));
    assert!(!opening_away.iter().any(|method| method == SCRIPT));

    let _stop = link.emergency_stop().unwrap();

    assert_eq!(
        away.next_request().await["method"],
        "printer.emergency_stop"
    );

    let second = link.send_typed("G29").unwrap();

    assert_eq!(away.next_request().await["method"], SCRIPT);

    let home = PretendServer::start_at(&port).await;
    let mut at_home = home.accept().await;

    let opening_at_home = at_home.answer_until(LAST_AT_OPENING).await;

    until(&link, &updates, is_live_at(Place::Home)).await;

    assert!(matches!(second.outcome(), Some(Err(CallError::Lost))));
    assert!(!opening_at_home.iter().any(|method| method == SCRIPT));

    let _stop = link.emergency_stop().unwrap();

    assert_eq!(
        at_home.next_request().await["method"],
        "printer.emergency_stop"
    );

    for said in [
        said_at_home.0,
        said_at_home.1,
        at_home.head,
        at_home.frames.join("\n"),
    ] {
        assert!(!said.contains(token.reveal()));
        assert!(!said.to_lowercase().contains("authorization"));
    }
}

#[tokio::test]
async fn the_connection_left_behind_is_closed_with_a_goodbye() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let port = HeldPort::take();

    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        ..options(port.number, &access)
    })
    .unwrap();

    let mut away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;

    let home = PretendServer::start_at(&port).await;
    let _at_home = home.accept_and_open().await;

    assert!(away.is_told_goodbye().await);
}

#[tokio::test]
async fn another_printer_at_the_same_address_gets_neither_key_nor_commands() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let stranger = PretendServer::start().await;

    let mut options = LinkOptions {
        pass: Some(pass),
        likeness: Some(Likeness {
            hostname: Some("ender".to_owned()),
            hardware: BTreeSet::from(["d8:3a:dd:00:00:02".to_owned()]),
            public_key: None,
            needs_no_key: false,
        }),
        ..options(stranger.port, &access)
    };

    options.session.credential = Some(Credential::ApiKey(KEY.to_owned()));

    let (link, updates) = Link::start(options).unwrap();

    let mut asked = stranger.accept().await;

    asked.answer_until("printer.info").await;

    let mut away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;

    let _stop = link.emergency_stop().unwrap();

    assert_eq!(
        away.next_request().await["method"],
        "printer.emergency_stop"
    );
    assert_eq!(
        asked.methods_until_closed().await,
        [
            "tiller.access.prove_identity",
            "machine.system_info",
            "printer.info"
        ]
    );
    assert!(!asked.frames.join("\n").contains(KEY));
}

#[tokio::test]
async fn a_printer_with_another_network_card_met_through_the_tunnel_is_known_by_it_at_home() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let port = HeldPort::take();

    let mut options = LinkOptions {
        pass: Some(pass),
        likeness: Some(Likeness {
            hardware: BTreeSet::from(["d8:3a:dd:00:00:02".to_owned()]),
            ..the_printer_known()
        }),
        ..options(port.number, &access)
    };

    options.session.learns_the_ways = true;

    let (link, updates) = Link::start(options).unwrap();

    let mut away = access.accept().await;

    away.answer_until("machine.system_info").await;
    until(&link, &updates, |link| {
        link.likeness()
            .is_some_and(|known| known.hardware.contains(HARDWARE))
    })
    .await;

    let home = PretendServer::start_at(&port).await;
    let _at_home = home.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Home)).await;
}

#[tokio::test]
async fn a_home_that_suddenly_asks_for_a_key_is_not_taken_while_the_tunnel_stands() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let stranger = PretendServer::start().await;

    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        ..options(stranger.port, &access)
    })
    .unwrap();

    let mut asked = stranger.accept().await;

    asked.answer_until("tiller.access.prove_identity").await;
    asked.refuse_twice_for_want_of_a_key().await;

    let _away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;
}

#[tokio::test]
async fn a_token_that_ended_is_renewed_and_the_app_is_told_the_new_one() {
    let mut access = PretendAccess::start().await;

    access.set(|state| state.token_lasts = 1);

    let pass = a_pass(&access).await;
    let old = pass.token().clone();

    access.set(|state| state.token_lasts = 900);

    let nobody = HeldPort::take();
    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        ..options(nobody.number, &access)
    })
    .unwrap();

    let PassNews::Renewed(renewed) = next_pass_news(&updates).await else {
        panic!("the pass is over");
    };
    let _away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;

    assert_ne!(renewed.token().reveal(), old.reveal());
    assert_eq!(
        access.set(|state| state.tokens_seen.clone()),
        [renewed.token().reveal()]
    );
}

#[tokio::test]
async fn a_session_that_ends_asks_for_a_sign_in_and_goes_on_with_the_new_pass() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;

    let nobody = HeldPort::take();
    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        ..options(nobody.number, &access)
    })
    .unwrap();

    let away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;
    access.set(|state| {
        state.good_token.clear();
        state.good_renewal.clear();
    });
    drop(away);

    assert!(matches!(next_pass_news(&updates).await, PassNews::Over));

    until(&link, &updates, is_waiting).await;

    let standing = link.standing();

    assert!(standing.problem().unwrap().is_answered_by_signing_in());
    assert!(!standing.problem().unwrap().only_a_sign_in_is_missing());
    assert_eq!(
        problem_away(&link).unwrap(),
        "the sign-in at Cloudflare is over"
    );
    assert_eq!(link.read(tiller_client::Session::phase), Phase::Offline);
    assert_eq!(access.set(|state| state.renewals), 1);

    let sign_in = SignIn::start(access.address(), WayBack::Loopback, SignIn::LASTS).unwrap();
    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);

    crate::signing_in::a_person_opens(&back).await;
    link.take_pass(Some(sign_in.finish().await.unwrap()));

    let _away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;
}

#[tokio::test]
async fn what_stands_in_the_way_outside_is_said_in_words() {
    let access = PretendAccess::start().await;
    let refused = r#"{"error":{"code":403,"message":"Not on this printer's list"}}"#;

    let answers = [
        (530, "", "the tunnel to the printer is down"),
        (502, "", "the printer's server behind it does not"),
        (403, "<html>", "not on the list"),
        (403, refused, "Not on this printer's list"),
        (302, "", "asks for a sign-in"),
    ];

    let nobody = HeldPort::take();

    for (status, body, words) in answers {
        access.set(|state| state.answers_instead = Some((status, body)));

        let (link, updates) = Link::start(options(nobody.number, &access)).unwrap();

        until(&link, &updates, is_waiting).await;

        let problem = problem_away(&link).unwrap();

        assert!(problem.contains(words), "{status}: {problem}");
        assert!(!problem.contains("<html>"));
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_token_is_never_sent_where_others_can_read_along() {
    let access = PretendAccess::start().await;
    let pass = a_pass(&access).await;
    let nobody = HeldPort::take();
    let port = access.address().port();
    let not_this_computer_by_name = format!("http://0.0.0.0:{port}").parse().unwrap();

    let (link, updates) = Link::start(LinkOptions {
        pass: Some(pass),
        away: Some(not_this_computer_by_name),
        ..options(nobody.number, &access)
    })
    .unwrap();

    until(&link, &updates, is_waiting).await;

    let seen = access.set(|state| state.tokens_seen.clone());

    assert_ne!(seen.len(), 0);
    assert!(seen.iter().all(String::is_empty));
}

#[tokio::test]
async fn a_printer_known_only_from_outside_is_never_looked_for_elsewhere() {
    let mut access = PretendAccess::start().await;

    let pass = a_pass(&access).await;
    let session = SessionOptions::new("test", "0", ClientKind::Desktop);

    let (link, updates) = Link::start(LinkOptions {
        away: Some(access.address()),
        pass: Some(pass),
        timing: hasty(),
        ..LinkOptions::new(access.address(), session)
    })
    .unwrap();

    let _away = access.accept_and_open().await;

    until(&link, &updates, is_live_at(Place::Away)).await;

    assert!(matches!(link.standing(), Standing::Connected(Place::Away)));
}
