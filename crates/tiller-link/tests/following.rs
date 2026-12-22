use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tiller_client::{CallError, Phase, SessionError, SessionOptions};
use tiller_link::{Link, LinkError, LinkOptions, Standing, Timing, Updates};
use tiller_protocol::calls::server::ClientKind;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::Notify,
    time::timeout,
};
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

const PATIENCE: Duration = Duration::from_secs(20);
const NEVER: Duration = Duration::from_hours(1);
const SCRIPT: &str = "printer.gcode.script";

struct PretendServer {
    listener: TcpListener,
    port: u16,
}

struct Client {
    socket: WebSocketStream<TcpStream>,
}

impl PretendServer {
    async fn start() -> Self {
        Self::start_at(0).await
    }

    async fn start_at(port: u16) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
        let port = listener.local_addr().unwrap().port();

        Self { listener, port }
    }

    async fn accept(&self) -> Client {
        let (stream, _) = timeout(PATIENCE, self.listener.accept())
            .await
            .unwrap()
            .unwrap();

        Client {
            socket: accept_async(stream).await.unwrap(),
        }
    }

    async fn accept_and_open(&self) -> Client {
        let mut client = self.accept().await;

        client.answer_until("server.gcode_store").await;
        client
    }
}

impl Client {
    async fn next_request(&mut self) -> Value {
        loop {
            let message = timeout(PATIENCE, self.socket.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();

            if let Message::Text(text) = message {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    async fn answer_until(&mut self, last: &str) -> Vec<String> {
        let mut methods = Vec::new();

        loop {
            let request = self.next_request().await;
            let method = request["method"].as_str().unwrap().to_owned();

            self.answer(&request).await;
            methods.push(method.clone());

            if method == last {
                return methods;
            }
        }
    }

    async fn answer(&mut self, request: &Value) {
        let result = match request["method"].as_str().unwrap() {
            "server.connection.identify" => json!({"connection_id": 1}),
            "server.info" => json!({"klippy_connected": true, "klippy_state": "ready"}),
            "printer.info" => json!({"state": "ready", "state_message": "Printer is ready"}),
            "printer.objects.list" => json!({"objects": ["extruder"]}),
            "printer.objects.subscribe" => json!({
                "eventtime": 1.0,
                "status": {"extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0}}
            }),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        };

        self.say(&json!({"jsonrpc": "2.0", "id": request["id"], "result": result}))
            .await;
    }

    async fn heat_to(&mut self, celsius: f64) {
        self.say(&json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [{"extruder": {"temperature": celsius}}, 2.0]
        }))
        .await;
    }

    async fn say(&mut self, message: &Value) {
        self.socket
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }
}

fn quick() -> Timing {
    Timing {
        first_wait: Duration::from_millis(20),
        longest_wait: Duration::from_millis(50),
        ..Timing::default()
    }
}

fn link_to(port: u16, timing: Timing) -> (Link, Updates) {
    let address = format!("127.0.0.1:{port}").parse().unwrap();
    let session = SessionOptions::new("test", "0", ClientKind::Desktop);

    let options = LinkOptions {
        timing,
        ..LinkOptions::new(address, session)
    };

    Link::start(options).unwrap()
}

async fn until(link: &Link, updates: &Updates, holds: impl Fn(&Link) -> bool) {
    while !holds(link) {
        timeout(PATIENCE, updates.next()).await.unwrap().unwrap();
    }
}

fn phase(link: &Link) -> Phase {
    link.read(tiller_client::Session::phase)
}

fn is_live(link: &Link) -> bool {
    phase(link) == Phase::Live
}

fn is_waiting(link: &Link) -> bool {
    matches!(link.standing(), Standing::Waiting { .. })
}

fn nozzle(link: &Link) -> Option<f64> {
    link.read(|session| {
        session
            .printer()
            .heater("extruder")
            .map(|heater| heater.temperature)
    })
}

#[tokio::test]
async fn a_session_opens_and_follows_the_printer() {
    let server = PretendServer::start().await;
    let (link, updates) = link_to(server.port, quick());

    let mut client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;

    assert!(matches!(link.standing(), Standing::Connected));
    assert_eq!(nozzle(&link), Some(20.0));

    client.heat_to(205.0).await;

    until(&link, &updates, |link| nozzle(link) == Some(205.0)).await;
}

#[tokio::test]
async fn a_server_that_goes_away_is_followed_again_when_it_is_back() {
    let server = PretendServer::start().await;
    let port = server.port;
    let (link, updates) = link_to(port, quick());

    let client = server.accept_and_open().await;

    until(&link, &updates, is_live).await;
    drop((client, server));
    until(&link, &updates, |link| {
        matches!(link.standing().problem(), Some(LinkError::Refused(_)))
    })
    .await;

    assert_eq!(phase(&link), Phase::Offline);

    let server = PretendServer::start_at(port).await;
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
    let server = PretendServer::start().await;
    let port = server.port;

    drop(server);

    let (link, updates) = link_to(port, quick());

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
