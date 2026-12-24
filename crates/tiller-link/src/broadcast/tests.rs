use std::time::Duration;

use async_channel::{Receiver, Sender, unbounded};
use futures_util::SinkExt as _;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::handshake::server::{ErrorResponse, Request, Response},
};

use super::*;

const PATIENCE: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(50);
const PICTURES: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace;\
                          boundary=frame\r\n\r\n--frame\r\n";
const BEGINS: &str = r#"{"begins":{"codec":"avc1.64001F"}}"#;

#[derive(Debug, PartialEq, Eq)]
enum Heard {
    Took(Piece),
    UpToDate,
    Over(String),
    Left,
}

struct Listener {
    tells: Sender<Heard>,
    leaves_after: usize,
}

struct Told(Receiver<Heard>);

impl Audience for Listener {
    fn take(&mut self, piece: Piece) -> ControlFlow<()> {
        let _nobody_may_listen = self.tells.try_send(Heard::Took(piece));

        self.leaves_after = self.leaves_after.saturating_sub(1);

        if self.leaves_after == 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn is_up_to_date(&mut self) -> ControlFlow<()> {
        let _nobody_may_listen = self.tells.try_send(Heard::UpToDate);

        ControlFlow::Continue(())
    }

    fn is_over(&mut self, why: LinkError) {
        let _nobody_may_listen = self.tells.try_send(Heard::Over(why.to_string()));
    }
}

impl Told {
    async fn next(&self) -> Heard {
        timeout(PATIENCE, self.0.recv())
            .await
            .unwrap()
            .unwrap_or(Heard::Left)
    }

    async fn next_piece(&self) -> Heard {
        loop {
            match self.next().await {
                Heard::UpToDate => {}
                heard => return heard,
            }
        }
    }
}

fn followed(port: u16, kind: BroadcastKind) -> Followed {
    Followed {
        address: format!("http://127.0.0.1:{port}/voron").parse().unwrap(),
        vouching: Vouching::default(),
        path: "/camera?action=stream".to_owned(),
        pass: None,
        kind,
        largest: 1000,
        first_within: PATIENCE,
        silence: PATIENCE,
    }
}

fn listen_to(followed: Followed, leaves_after: usize) -> (Broadcast, Told) {
    let (tells, told) = unbounded();
    let broadcast = Broadcast::follow(
        followed,
        Listener {
            tells,
            leaves_after,
        },
    )
    .unwrap();

    (broadcast, Told(told))
}

async fn listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();

    (listener, port)
}

async fn welcome(listener: &TcpListener) -> (TcpStream, String) {
    let (mut stream, _) = timeout(PATIENCE, listener.accept()).await.unwrap().unwrap();
    let mut asked = Vec::new();

    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(stream.read_u8().await.unwrap());
    }

    (stream, String::from_utf8(asked).unwrap())
}

fn part(picture: &str) -> Vec<u8> {
    format!(
        "Content-Length: {}\r\n\r\n{picture}\r\n--frame\r\n",
        picture.len()
    )
    .into_bytes()
}

fn picture(words: &str) -> Heard {
    Heard::Took(Piece::Picture(words.into()))
}

#[tokio::test]
async fn pictures_come_one_after_another_and_the_last_is_shown_once_no_other_waits() {
    let (listener, port) = listener().await;
    let (_broadcast, told) = listen_to(followed(port, BroadcastKind::Pictures), usize::MAX);

    let (mut stream, asked) = welcome(&listener).await;

    assert!(asked.starts_with("GET /voron/camera?action=stream HTTP/1.0\r\n"));

    stream
        .write_all(&[PICTURES, &part("one"), &part("two")].concat())
        .await
        .unwrap();

    assert_eq!(told.next().await, picture("one"));
    assert_eq!(told.next_piece().await, picture("two"));
    assert_eq!(told.next().await, Heard::UpToDate);

    stream.write_all(&part("three")).await.unwrap();

    assert_eq!(told.next().await, picture("three"));
    assert_eq!(told.next().await, Heard::UpToDate);

    drop(stream);

    assert!(matches!(told.next().await, Heard::Over(_)));
    assert_eq!(told.next().await, Heard::Left);
}

#[tokio::test]
async fn video_comes_through_a_socket_under_the_printers_path_with_the_pass() {
    let (listener, port) = listener().await;
    let (_broadcast, told) = listen_to(
        Followed {
            pass: Some(Secret::new("a-pass".to_owned())),
            path: "/camera/video?token=once".to_owned(),
            ..followed(port, BroadcastKind::Video)
        },
        usize::MAX,
    );
    let mut asked = None;

    let (stream, _) = listener.accept().await.unwrap();

    #[allow(clippy::result_large_err)]
    let note = |request: &Request, welcome: Response| -> Result<Response, ErrorResponse> {
        let pass = request.headers()["authorization"].to_str().unwrap();

        asked = Some((request.uri().to_string(), pass.to_owned()));
        Ok(welcome)
    };
    let mut socket = accept_hdr_async(stream, note).await.unwrap();

    socket.send(Message::text(BEGINS)).await.unwrap();
    socket
        .send(Message::binary(b"head".to_vec()))
        .await
        .unwrap();

    assert_eq!(
        told.next_piece().await,
        Heard::Took(Piece::Words(BEGINS.to_owned()))
    );
    assert_eq!(
        told.next_piece().await,
        Heard::Took(Piece::Video(b"head".to_vec()))
    );

    let (path, pass) = asked.unwrap();

    assert!(path.ends_with("/voron/camera/video?token=once"), "{path}");
    assert_eq!(pass, "Bearer a-pass");
}

#[tokio::test]
async fn a_broadcast_nobody_wants_any_more_hangs_up() {
    let (listener, port) = listener().await;
    let (broadcast, told) = listen_to(followed(port, BroadcastKind::Pictures), usize::MAX);
    let (mut stream, _) = welcome(&listener).await;

    stream
        .write_all(&[PICTURES, &part("one")].concat())
        .await
        .unwrap();

    assert_eq!(told.next().await, picture("one"));

    drop(broadcast);

    let hung_up = timeout(PATIENCE, stream.read_to_end(&mut Vec::new())).await;

    assert!(hung_up.is_ok());
    assert!(!matches!(told.next_piece().await, Heard::Over(_)));
}

#[tokio::test]
async fn an_audience_that_leaves_ends_the_broadcast_without_a_reason() {
    let (listener, port) = listener().await;
    let (_broadcast, told) = listen_to(followed(port, BroadcastKind::Pictures), 1);
    let (mut stream, _) = welcome(&listener).await;

    stream
        .write_all(&[PICTURES, &part("one")].concat())
        .await
        .unwrap();

    assert_eq!(told.next().await, picture("one"));
    assert_eq!(told.next().await, Heard::Left);
}

#[tokio::test]
async fn a_camera_that_falls_silent_is_given_up() {
    let (listener, port) = listener().await;
    let (_broadcast, told) = listen_to(
        Followed {
            silence: SHORT,
            ..followed(port, BroadcastKind::Pictures)
        },
        usize::MAX,
    );
    let (mut stream, _) = welcome(&listener).await;

    stream
        .write_all(&[PICTURES, &part("one")].concat())
        .await
        .unwrap();

    assert_eq!(told.next().await, picture("one"));
    assert_eq!(
        told.next_piece().await,
        Heard::Over(LinkError::Silent.to_string())
    );
}

#[tokio::test]
async fn what_answers_without_pictures_is_told_in_words() {
    for (answer, expected) in [
        (
            &b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<p>"[..],
            "is no stream of pictures",
        ),
        (b"HTTP/1.1 404 Not Found\r\n\r\n", "has nothing at /camera"),
        (
            b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n",
            "does not let this app in",
        ),
    ] {
        let (listener, port) = listener().await;
        let (_broadcast, told) = listen_to(followed(port, BroadcastKind::Pictures), usize::MAX);
        let (mut stream, _) = welcome(&listener).await;

        stream.write_all(answer).await.unwrap();
        drop(stream);

        let Heard::Over(why) = told.next().await else {
            panic!("{expected}");
        };

        assert!(why.contains(expected), "{why}");
    }
}
