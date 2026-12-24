use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::json;
use tiller_client::{CallError, Phase, Place, SessionError, TimelapseChoices, TimelapseDeed};
use tiller_link::{LinkError, Standing, Timing};
use tiller_protocol::calls::timelapse::TimelapseSettings;
use tokio::{sync::Notify, time::timeout};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    held_port::HeldPort,
    pretend::{
        NEVER, PATIENCE, PretendServer, SCRIPT, is_live, is_waiting, link_to, nozzle, phase, quick,
        until,
    },
};

#[tokio::test]
async fn a_session_opens_and_follows_the_printer() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    assert!(matches!(link.standing(), Standing::Connected(Place::Home)));
    assert_eq!(nozzle(&link), Some(20.0));

    client.heat_to(205.0).await;

    until(&link, &updates, |link| nozzle(link) == Some(205.0)).await;
}

#[tokio::test]
async fn the_standing_and_the_session_are_always_read_of_one_moment() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let link = Arc::new(link);
    let is_over = Arc::new(AtomicBool::new(false));
    let reading = thread::spawn({
        let (link, is_over) = (Arc::clone(&link), Arc::clone(&is_over));

        move || {
            while !is_over.load(Ordering::Relaxed) {
                let (is_connected, phase) = link.read_with_standing(|session, standing| {
                    (standing.place().is_some(), session.phase())
                });

                assert_eq!(is_connected, phase != Phase::Offline);
            }
        }
    });

    for _ in 0..5 {
        let client = server.accept_and_open().await;

        until(&link, &updates, is_live).await;
        drop(client);
        until(&link, &updates, |link| phase(link) == Phase::Offline).await;
    }

    is_over.store(true, Ordering::Relaxed);
    reading.join().unwrap();
}

#[tokio::test]
async fn a_server_that_goes_away_is_followed_again_when_it_is_back() {
    let port = HeldPort::take();
    let server = PretendServer::start_at(&port).await;
    let (link, updates) = link_to(port.number, quick());

    let client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;
    drop((client, server));
    until(&link, &updates, |link| {
        matches!(link.standing().problem(), Some(LinkError::Refused(_)))
    })
    .await;

    assert_eq!(phase(&link), Phase::Offline);

    let server = PretendServer::start_at(&port).await;
    let mut client = server.accept_and_open().await;

    client.heat_to(60.0).await;

    until(&link, &updates, |link| {
        is_live(link) && nozzle(link) == Some(60.0)
    })
    .await;
}

#[tokio::test]
async fn a_call_in_flight_is_reported_lost_and_never_sent_again() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    let ticket = link.send_typed("G28").unwrap();
    let asked = client.next_request().await;

    assert_eq!(asked["method"], SCRIPT);

    drop(client);
    until(&link, &updates, |_| !ticket.is_waiting()).await;

    assert!(matches!(ticket.outcome(), Some(Err(CallError::Lost))));

    let mut client = server.accept().await;

    let opening = client.answer_until("server.gcode_store").await;

    until(&link, &updates, is_live).await;

    let _stop = link.emergency_stop().unwrap();
    let next = client.next_request().await;

    assert!(!opening.iter().any(|method| method == SCRIPT));
    assert_eq!(next["method"], "printer.emergency_stop");
}

#[tokio::test]
async fn nothing_is_kept_for_later_while_there_is_no_connection() {
    let port = HeldPort::take();
    let (link, updates) = link_to(port.number, quick());

    until(&link, &updates, is_waiting).await;

    assert!(matches!(
        link.send_typed("G28"),
        Err(SessionError::NotConnected)
    ));
    assert!(matches!(
        link.emergency_stop(),
        Err(SessionError::NotConnected)
    ));
}

#[tokio::test]
async fn a_server_that_falls_silent_is_noticed() {
    let timing = Timing {
        ping_after: Duration::from_millis(50),
        silence: Duration::from_millis(200),
        first_wait: NEVER,
        longest_wait: NEVER,
        ..Timing::default()
    };
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    let _frozen = server.accept_and_open().await;

    until(&link, &updates, is_waiting).await;

    assert!(matches!(link.standing().problem(), Some(LinkError::Silent)));
    assert_eq!(phase(&link), Phase::Offline);
}

#[tokio::test]
async fn a_quiet_server_that_answers_pings_is_kept() {
    let timing = Timing {
        ping_after: Duration::from_millis(100),
        silence: Duration::from_millis(400),
        first_wait: NEVER,
        longest_wait: NEVER,
        ..Timing::default()
    };
    let more_than_the_silence_holds = 8;
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    let mut client = server.accept_and_open().await;
    let mut pings = 0;

    until(&link, &updates, is_live).await;

    while pings < more_than_the_silence_holds {
        let message = timeout(PATIENCE, client.socket.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();

        pings += usize::from(message.is_ping());
    }

    assert!(is_live(&link));
}

#[tokio::test]
async fn asking_to_check_ends_a_long_wait() {
    let timing = Timing {
        first_wait: NEVER,
        longest_wait: NEVER,
        ..Timing::default()
    };
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    drop(server.accept().await);
    until(&link, &updates, is_waiting).await;
    link.check_now();

    let _client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;
}

#[tokio::test]
async fn asking_to_check_finds_a_connection_that_died_unnoticed() {
    let timing = Timing {
        ping_after: NEVER,
        silence: NEVER,
        probe: Duration::from_millis(100),
        first_wait: NEVER,
        longest_wait: NEVER,
        ..Timing::default()
    };
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    let mut frozen = server.accept_and_open().await;

    frozen.heat_to(30.0).await;
    until(&link, &updates, |link| nozzle(link) == Some(30.0)).await;
    link.check_now();
    until(&link, &updates, is_waiting).await;

    assert!(matches!(link.standing().problem(), Some(LinkError::Silent)));
}

#[tokio::test]
async fn what_does_not_speak_json_rpc_is_not_a_printers_server() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept().await;

    client
        .socket
        .send(Message::text("welcome to the chat"))
        .await
        .unwrap();

    until(&link, &updates, |link| {
        matches!(
            link.standing().problem(),
            Some(LinkError::NotAPrintersServer(_))
        )
    })
    .await;
}

#[tokio::test]
async fn closing_writes_what_was_pressed_says_goodbye_and_ends_the_news() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    let ticket = link.emergency_stop().unwrap();

    link.close();

    let asked = client.next_request().await;
    let goodbye = client.socket.next().await.unwrap().unwrap();

    assert_eq!(asked["method"], "printer.emergency_stop");
    assert!(goodbye.is_close());

    while client.socket.next().await.is_some() {}
    while timeout(PATIENCE, updates.next()).await.unwrap().is_some() {}

    assert!(matches!(link.standing(), Standing::Closed));
    assert!(matches!(ticket.outcome(), Some(Err(CallError::Lost))));
}

#[tokio::test]
async fn closing_does_not_wait_for_a_server_that_stopped_answering() {
    let timing = Timing {
        farewell: Duration::from_millis(50),
        silence: NEVER,
        ..Timing::default()
    };
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    let _frozen = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    let link = Arc::new(link);
    let closed = Arc::new(Notify::new());

    std::thread::spawn({
        let (link, closed) = (Arc::clone(&link), Arc::clone(&closed));

        move || {
            link.close_and_wait();
            closed.notify_one();
        }
    });
    timeout(PATIENCE, closed.notified()).await.unwrap();

    assert!(matches!(link.standing(), Standing::Closed));
}

#[tokio::test]
async fn a_link_that_is_dropped_lets_go_of_the_server() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;
    drop(link);

    while let Some(Ok(_)) = timeout(PATIENCE, client.socket.next()).await.unwrap() {}
    while timeout(PATIENCE, updates.next()).await.unwrap().is_some() {}
}

#[tokio::test]
async fn a_render_waiting_for_an_unanswered_setting_ends_with_the_links_silence() {
    let timing = Timing {
        ping_after: Duration::from_millis(50),
        silence: Duration::from_millis(200),
        first_wait: NEVER,
        longest_wait: NEVER,
        ..Timing::default()
    };
    let server = PretendServer::start().await;

    let (link, updates) = link_to(server.port, timing);

    let mut client = server.accept().await;

    loop {
        let request = client.next_request().await;
        let method = request["method"].as_str().unwrap().to_owned();

        if method == "server.info" {
            client
                .say(&json!({
                    "jsonrpc": "2.0",
                    "id": request["id"],
                    "result": {
                        "klippy_connected": true,
                        "klippy_state": "ready",
                        "moonraker_version": "v0.9.3-0",
                        "components": ["tiller", "timelapse", "webcam"]
                    }
                }))
                .await;
        } else {
            client.answer(&request).await;
        }

        if method == "server.gcode_store" {
            break;
        }
    }

    until(&link, &updates, is_live).await;
    link.read_timelapse();

    let settings = serde_json::to_value(TimelapseSettings::default()).unwrap();

    loop {
        let request = client.next_request().await;
        let method = request["method"].as_str().unwrap().to_owned();
        let result = match method.as_str() {
            "machine.timelapse.get_settings" => settings.clone(),

            "tiller.timelapse.status" => json!({
                "print": "benchy.gcode",
                "is_recording": false,
                "frames": 5,
                "missed_frames": 0,
                "last_frame": "3/frame000005.jpg",
                "is_waiting_to_be_rendered": false,
                "render_progress": null,
                "trouble": null
            }),

            "server.webcams.list" => json!({"webcams": []}),
            _ => json!("ok"),
        };

        client
            .say(&json!({"jsonrpc": "2.0", "id": request["id"], "result": result}))
            .await;

        if method == "server.webcams.list" {
            break;
        }
    }

    until(&link, &updates, |link| {
        link.read(|session| {
            TimelapseChoices::of(session).is_some()
                && session.offer(&TimelapseDeed::Render.into()).is_offered()
        })
    })
    .await;

    let change = link.read(|session| {
        let choices = TimelapseChoices::of(session).unwrap();

        choices
            .first
            .into_iter()
            .find(|shown| shown.setting == "output_framerate")
            .unwrap()
            .at(24.0)
    });

    let setting = link.press(&change, None).unwrap();
    let render = link.press(&TimelapseDeed::Render.into(), None).unwrap();

    let asked = client.next_request().await;

    assert_eq!(asked["method"], "machine.timelapse.post_settings");

    until(&link, &updates, is_waiting).await;

    assert!(matches!(link.standing().problem(), Some(LinkError::Silent)));
    assert!(matches!(setting.outcome(), Some(Err(CallError::Lost))));
    assert!(matches!(render.outcome(), Some(Err(CallError::Lost))));
    assert!(
        !client
            .frames
            .iter()
            .any(|frame| frame.contains("machine.timelapse.render"))
    );
}
