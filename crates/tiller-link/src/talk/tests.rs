use std::future::ready;

use tiller_client::{Place, Session, SessionOptions};
use tiller_protocol::calls::server::ClientKind;
use tokio::{
    io::{DuplexStream, duplex},
    net::TcpListener,
    time::advance,
};
use tokio_tungstenite::{accept_async, tungstenite::protocol::Role};

use super::*;
use crate::{Standing, connect::connect, shared::Showing, trust::Trust};

const SMALLER_THAN_ONE_FRAME: usize = 16;

fn shared() -> Shared {
    let options = SessionOptions::new("test", "0", ClientKind::Desktop);

    Shared::new(Session::new(options), None, None).0
}

async fn home_that_is_ready() -> Opened {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address: Address = listener.local_addr().unwrap().to_string().parse().unwrap();
    let trust = Trust::in_public_authorities().unwrap();
    let limit = Duration::from_secs(10);

    let (socket, _) = tokio::join!(connect(&address, &trust, limit), async {
        accept_async(listener.accept().await.unwrap().0).await
    });

    Opened {
        socket: socket.unwrap(),
        address,
        place: Place::Home,
        showing: Showing::AKey,
    }
}

async fn talk(
    shared: &Shared,
    socket: WebSocketStream<DuplexStream>,
    address: &Address,
    timing: &Timing,
) -> LinkError {
    match talk_until_relieved(shared, socket, address, timing, pending()).await {
        Parting::Lost(problem) => problem,
        Parting::Relieved { .. } => unreachable!("nothing relieves it"),
    }
}

async fn pipe() -> (WebSocketStream<DuplexStream>, WebSocketStream<DuplexStream>) {
    let (ours, theirs) = duplex(SMALLER_THAN_ONE_FRAME);

    (
        WebSocketStream::from_raw_socket(ours, Role::Client, None).await,
        WebSocketStream::from_raw_socket(theirs, Role::Server, None).await,
    )
}

async fn frames_until_closed(mut server: WebSocketStream<DuplexStream>) -> Vec<String> {
    let mut frames = Vec::new();

    while let Some(Ok(message)) = server.next().await {
        if let Message::Text(text) = message {
            frames.push(text.to_string());
        }
    }

    frames
}

fn type_a_line(shared: &Shared, line: &str) {
    shared
        .change(|session, now| session.send_typed(now, line))
        .unwrap();
}

#[tokio::test]
async fn the_emergency_stop_overtakes_what_waits_behind_a_slow_connection() {
    let shared = shared();
    let address = "voron.local".parse().unwrap();
    let timing = Timing::default();
    let (ours, theirs) = pipe().await;

    shared.opened(Place::Home, Showing::AKey);

    for line in ["G28", "G1 X10", "G1 X20"] {
        type_a_line(&shared, line);
    }

    let talking = talk(&shared, ours, &address, &timing);
    let pressing = async {
        yield_now().await;
        type_a_line(&shared, "M112");
        shared.close();
        frames_until_closed(theirs).await
    };

    let (_, frames) = tokio::join!(talking, pressing);

    assert_eq!(frames.len(), 5);
    assert!(frames[0].contains("server.connection.identify"));
    assert!(frames[1].contains("printer.emergency_stop"));
    assert!(frames[2].contains("G28"));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_takes_nothing_is_given_up() {
    let shared = shared();
    let address = "voron.local".parse().unwrap();
    let timing = Timing {
        silence: Duration::from_millis(50),
        ..Timing::default()
    };
    let (ours, theirs) = pipe().await;
    let (_unread, mut speaking) = {
        let (sink, stream) = theirs.split();

        (stream, sink)
    };

    shared.opened(Place::Home, Showing::AKey);

    let chatter = async {
        loop {
            let notice = r#"{"jsonrpc":"2.0","method":"notify_proc_stat_update","params":[]}"#;

            if speaking.send(Message::text(notice)).await.is_err() {
                pending::<()>().await;
            }

            advance(Duration::from_millis(1)).await;
        }
    };
    let problem = select! {
        problem = talk(&shared, ours, &address, &timing) => problem,
        () = chatter => unreachable!("the chatter never ends"),
    };

    assert!(matches!(problem, LinkError::NotReading));
}

#[tokio::test]
async fn a_stop_pressed_while_changing_over_goes_out_before_the_connection_is_left() {
    let shared = shared();
    let address = "voron.local".parse().unwrap();
    let timing = Timing::default();
    let (ours, theirs) = pipe().await;

    shared.opened(Place::Away, Showing::AKey);
    type_a_line(&shared, "G28");
    type_a_line(&shared, "M112");

    let home = home_that_is_ready().await;
    let talking = async {
        match talk_until_relieved(&shared, ours, &address, &timing, ready(home)).await {
            Parting::Relieved { old, by } => {
                drop(old);
                by.place
            }

            Parting::Lost(problem) => panic!("{problem}"),
        }
    };

    let (place, frames) = tokio::join!(talking, frames_until_closed(theirs));

    assert_eq!(place, Place::Home);
    assert_eq!(frames.len(), 3);
    assert!(frames[0].contains("printer.emergency_stop"));
    assert!(frames[2].contains("G28"));
    assert!(matches!(
        shared.standing(),
        Standing::Connected(Place::Home)
    ));
}
