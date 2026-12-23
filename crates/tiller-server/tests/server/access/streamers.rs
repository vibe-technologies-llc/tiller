use std::{net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::{App, Limits, NamedPathError, Registry, ServerError};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpSocket, TcpStream},
    sync::watch,
    time::{sleep, timeout},
};

use crate::access::{
    bench::{KEY, PATIENCE, Printer, nobody_trusted},
    cameras::{Watching, head_at, status_at, with_a_camera_and},
};

const PART: &str = "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\r\nJPEG\r\n";
const STREAM: &str = "HTTP/1.0 200 OK\r\nServer: MJPG-Streamer/0.2\r\n\
                      Content-Type: multipart/x-mixed-replace;boundary=frame\r\n\r\n";
const SNAPSHOT: &str = "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\
                        Set-Cookie: session=theirs\r\nAccess-Control-Allow-Origin: *\r\n\r\nJPEG";
const PAGE: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 27\r\n\
                    Set-Cookie: session=theirs\r\n\r\n<script>alert(1)</script>\r\n";
const MOVED: &str = "HTTP/1.1 302 Found\r\nLocation: http://camera.lan/\r\n\r\n";
const LOGIN: &str = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic\r\n\
                     Content-Type: image/jpeg\r\nContent-Length: 0\r\n\r\n";
const TYPELESS: &str = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nJPEG";
const NO_HTTP: &str = "SSH-2.0-OpenSSH_9.9\r\n\r\n";
const BETWEEN_PICTURES: Duration = Duration::from_millis(5);

struct Shared {
    asked: Mutex<Vec<String>>,
    watched: watch::Sender<usize>,
}

struct PretendStreamer {
    address: SocketAddr,
    shared: Arc<Shared>,
}

impl PretendStreamer {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let shared = Arc::new(Shared {
            asked: Mutex::default(),
            watched: watch::Sender::default(),
        });

        let answering = shared.clone();

        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, answering.clone()));
            }
        });

        Self { address, shared }
    }

    fn at_webcam(&self, config: Config) -> Config {
        named(config, json!({"/webcam": {"port": self.address.port()}}))
    }

    fn asked(&self) -> Vec<String> {
        self.shared.asked.lock().clone()
    }

    fn lines_asked(&self) -> Vec<String> {
        self.asked()
            .iter()
            .map(|asked| asked.lines().next().unwrap().to_owned())
            .collect()
    }

    async fn is_watched_by(&self, viewers: usize) {
        let mut watched = self.shared.watched.subscribe();

        timeout(PATIENCE, watched.wait_for(|now| *now == viewers))
            .await
            .unwrap()
            .unwrap();
    }
}

async fn answer(mut stream: TcpStream, shared: Arc<Shared>) {
    let mut asked = Vec::new();

    while !asked.ends_with(b"\r\n\r\n") {
        let Ok(byte) = stream.read_u8().await else {
            return;
        };

        asked.push(byte);
    }

    let asked = String::from_utf8(asked).unwrap();
    let says = |known: &str| asked.lines().next().unwrap().contains(known);

    let answer = [
        ("action=snapshot", SNAPSHOT),
        ("page", PAGE),
        ("moved", MOVED),
        ("login", LOGIN),
        ("typeless", TYPELESS),
        ("no-http", NO_HTTP),
        ("hangs-up", ""),
    ]
    .into_iter()
    .find(|(known, _)| says(known))
    .map(|(_, answer)| answer);
    let is_silent = says("silent");
    let is_large = says("large");

    shared.asked.lock().push(asked);

    if let Some(answer) = answer {
        let _ = stream.write_all(answer.as_bytes()).await;
    } else if is_silent {
        let _ = stream.read_u8().await;
    } else {
        shared.watched.send_modify(|now| *now += 1);
        show_pictures(stream, is_large).await;
        shared.watched.send_modify(|now| *now -= 1);
    }
}

async fn show_pictures(mut stream: TcpStream, are_large: bool) {
    let part = if are_large {
        PART.repeat(10_000)
    } else {
        PART.to_owned()
    };

    if stream.write_all(STREAM.as_bytes()).await.is_err() {
        return;
    }

    while stream.write_all(part.as_bytes()).await.is_ok() {
        sleep(BETWEEN_PICTURES).await;
    }
}

fn named(mut config: Config, paths: Value) -> Config {
    config.cameras.paths = serde_json::from_value(paths).unwrap();
    config
}

fn at(printer: &Printer, path: &str) -> String {
    format!("http://{}{path}", printer.address)
}

#[tokio::test]
async fn a_streamer_is_watched_through_a_named_path_for_as_long_as_somebody_looks() {
    let streamer = PretendStreamer::start().await;
    let (_programs, printer, _) =
        with_a_camera_and(streamer.at_webcam(Config::default()), Limits::default()).await;

    let mut watching = Watching::at(&at(&printer, "/webcam/?action=stream")).await;

    let head = watching.sees("\r\n\r\n").await;

    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(
        head.contains("content-type: multipart/x-mixed-replace;boundary=frame"),
        "{head}"
    );

    for _ in 0..20 {
        watching.sees(PART).await;
    }

    streamer.is_watched_by(1).await;
    drop(watching);
    streamer.is_watched_by(0).await;

    let (status, picture) = printer.send("GET /webcam/?action=snapshot", &[], "").await;
    let first_picture = head_at(&at(&printer, "/webcam")).await;

    assert_eq!((status, picture), (200, json!("JPEG")));
    assert!(first_picture.contains("boundary=frame"), "{first_picture}");
    assert_eq!(
        streamer.lines_asked(),
        [
            "GET /?action=stream HTTP/1.1",
            "GET /?action=snapshot HTTP/1.1",
            "GET / HTTP/1.1"
        ]
    );
}

#[tokio::test]
async fn only_a_named_path_leads_to_a_streamer_and_only_below_its_folder() {
    let streamer = PretendStreamer::start().await;
    let config = named(
        Config::default(),
        json!({"/cams/door": {"port": streamer.address.port(), "path": "/door"}}),
    );
    let printer = Printer::start(config, Limits::default()).await;

    for path in [
        "/webcam/?action=snapshot",
        "/webcam?action=snapshot",
        "/webcam/snapshot",
        "/cams/door/../?action=snapshot",
        "/cams/door/%2e%2e/?action=snapshot",
        "/cams/door/a/..%2f../?action=snapshot",
    ] {
        let (status, answer) = printer.send(&format!("GET {path}"), &[], "").await;

        assert_eq!(status, 404, "{path}");
        assert_eq!(answer["error"]["code"], 404, "{path}");
    }

    for path in ["/cams/?action=snapshot", "/cams/doors?action=snapshot"] {
        printer.send(&format!("GET {path}"), &[], "").await;
    }

    for verb in ["POST", "PUT", "DELETE", "OPTIONS"] {
        let line = format!("{verb} /cams/door/?action=snapshot");

        assert_eq!(printer.send(&line, &[], "").await.0, 405, "{line}");
    }

    assert_eq!(streamer.asked(), Vec::<String>::new());

    let (status, _) = printer
        .send("GET /cams/door/a%20b?action=snapshot", &[], "")
        .await;

    assert_eq!(status, 200);
    assert_eq!(
        streamer.lines_asked(),
        ["GET /door/a%20b?action=snapshot HTTP/1.1"]
    );
}

#[tokio::test]
async fn a_streamer_hears_what_is_asked_for_and_nothing_of_who_asks() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(Config::default()), Limits::default()).await;
    let ada = printer.create("ada").await;
    let bearer = format!("Bearer {}", ada.token);
    let once = printer.one_shot_token().await;

    let line = format!(
        "GET http://camera.lan/webcam/?action=snapshot&token={once}&access_token={}\
         &camera_token=key.17.signature&n=1",
        ada.token
    );
    let (status, _) = printer
        .send(
            &line,
            &[
                ("authorization", &bearer),
                ("x-access-token", &ada.token),
                ("x-api-key", KEY),
                ("cookie", "CF_Authorization=signed"),
                ("cf-access-jwt-assertion", "signed"),
                ("x-forwarded-for", "192.168.1.7"),
                ("x-forwarded-host", "camera.lan"),
                ("referer", "http://printer.lan/?token=once"),
                ("user-agent", "a phone"),
            ],
            "",
        )
        .await;

    assert_eq!(status, 200);
    assert_eq!(
        streamer.asked(),
        [format!(
            "GET /?action=snapshot&n=1 HTTP/1.1\r\nhost: {}\r\nuser-agent: tillerd/{}\r\n\
             accept: */*\r\nconnection: close\r\n\r\n",
            streamer.address,
            env!("CARGO_PKG_VERSION")
        )]
    );
}

#[tokio::test]
async fn what_a_streamer_sends_cannot_act_as_a_page_of_ours() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(Config::default()), Limits::default()).await;
    let port = streamer.address.port();

    for (path, why) in [
        ("page", "gave neither pictures nor video"),
        ("typeless", "gave neither pictures nor video"),
        ("moved", "answered 302 Found"),
        ("login", "answered 401 Unauthorized"),
        ("no-http", "gave no proper answer"),
        ("hangs-up", "gave no proper answer"),
    ] {
        let (status, answer) = printer.send(&format!("GET /webcam/{path}"), &[], "").await;

        assert_eq!(status, 502, "{path}");
        assert_eq!(
            answer,
            json!({"error": {
                "code": 502,
                "message": format!("the streamer on port {port} {why}"),
            }})
        );

        let head = head_at(&at(&printer, &format!("/webcam/{path}"))).await;

        for header in ["set-cookie", "location", "www-authenticate"] {
            assert!(!head.contains(header), "{head}");
        }
    }

    for action in ["stream", "snapshot"] {
        let head = head_at(&at(&printer, &format!("/webcam/?action={action}"))).await;

        assert!(
            head.contains("content-security-policy: sandbox\r\n"),
            "{head}"
        );
        assert!(
            head.contains("x-content-type-options: nosniff\r\n"),
            "{head}"
        );
        assert!(head.contains("referrer-policy: no-referrer\r\n"), "{head}");
        assert!(head.contains("cache-control: no-cache, no-store"), "{head}");
        assert!(!head.contains("set-cookie"), "{head}");
        assert!(!head.contains("access-control"), "{head}");
    }
}

#[tokio::test]
async fn a_streamer_is_shown_only_to_who_may_watch_and_no_longer_than_that() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(nobody_trusted()), Limits::default()).await;
    let ada = printer.create("ada").await;
    let stream = at(&printer, "/webcam/?action=stream");

    assert_eq!(status_at(&stream).await, 401);
    assert_eq!(status_at(&at(&printer, "/webcam")).await, 401);
    assert_eq!(streamer.asked(), Vec::<String>::new());

    let with_a_key = format!("{stream}&token={}", printer.one_shot_token().await);

    assert_eq!(status_at(&with_a_key).await, 200);
    assert_eq!(status_at(&with_a_key).await, 401);

    streamer.is_watched_by(0).await;

    let mut watching = Watching::at(&format!("{stream}&access_token={}", ada.token)).await;

    watching.sees(PART).await;
    streamer.is_watched_by(1).await;

    let (status, _) = printer.with_token("POST /access/logout", &ada.token).await;

    assert_eq!(status, 200);

    watching.until_cut_off().await;
    streamer.is_watched_by(0).await;
}

#[tokio::test]
async fn a_streamer_that_is_gone_or_silent_is_said_to_be() {
    let streamer = PretendStreamer::start().await;
    let held = TcpSocket::new_v4().unwrap();

    held.bind("127.0.0.1:0".parse().unwrap()).unwrap();

    let gone = held.local_addr().unwrap().port();
    let limits = Limits {
        camera_picture: Duration::from_millis(500),
        ..Limits::default()
    };
    let config = named(
        Config::default(),
        json!({"/gone": {"port": gone}, "/here": {"port": streamer.address.port()}}),
    );

    let printer = Printer::start(config, limits).await;

    let of_the_gone = printer.send("GET /gone/?action=stream", &[], "").await;
    let of_the_silent = printer.send("GET /here/silent", &[], "").await;

    assert_eq!(
        of_the_gone,
        (
            502,
            json!({"error": {
                "code": 502,
                "message": format!("the streamer on port {gone} cannot be reached"),
            }})
        )
    );
    assert_eq!(of_the_silent.0, 504);
    assert_eq!(of_the_silent.1["error"]["code"], 504);
}

#[tokio::test]
async fn only_so_many_streams_are_passed_on_at_once() {
    let streamer = PretendStreamer::start().await;
    let limits = Limits {
        streams_passed_on: 1,
        ..Limits::default()
    };

    let printer = Printer::start(streamer.at_webcam(Config::default()), limits).await;
    let stream = at(&printer, "/webcam/?action=stream");

    let mut watching = Watching::at(&stream).await;

    watching.sees(PART).await;

    let refused = printer.send("GET /webcam/?action=stream", &[], "").await;

    assert_eq!(refused.0, 503);
    assert_eq!(
        refused.1["error"]["message"],
        "at most 1 streams of streamers are passed on at once"
    );

    drop(watching);
    is_watched_again(&stream).await;
}

async fn is_watched_again(stream: &str) {
    timeout(PATIENCE, async {
        while status_at(stream).await != 200 {
            sleep(BETWEEN_PICTURES).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_client_that_stops_reading_holds_up_nobody_and_is_let_go() {
    let streamer = PretendStreamer::start().await;
    let limits = Limits {
        streams_passed_on: 2,
        silence: Duration::from_millis(300),
        ..Limits::default()
    };

    let printer = Printer::start(streamer.at_webcam(Config::default()), limits).await;

    let deaf = Watching::at(&at(&printer, "/webcam/large")).await;
    let mut other = Watching::at(&at(&printer, "/webcam/?action=stream")).await;

    streamer.is_watched_by(2).await;
    other.sees(PART).await;
    streamer.is_watched_by(1).await;
    other.sees(PART).await;

    drop(deaf);
}

#[tokio::test]
async fn a_camera_below_a_named_path_is_tested_at_its_streamer() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(Config::default()), Limits::default()).await;

    for (snapshot, is_reachable) in [("?action=snapshot", true), ("moved", false)] {
        printer
            .with_key(
                "POST /server/webcams/item",
                json!({
                    "name": "bed",
                    "stream_url": "/webcam/?action=stream",
                    "snapshot_url": format!("/webcam/{snapshot}"),
                }),
            )
            .await;

        let tested = printer
            .with_key("POST /server/webcams/test?name=bed", json!({}))
            .await;

        assert_eq!(
            tested,
            json!({
                "name": "bed",
                "snapshot_reachable": is_reachable,
                "snapshot_url": format!("http://{}/{snapshot}", streamer.address),
                "stream_url": format!("http://{}/?action=stream", streamer.address),
            })
        );
    }
}

#[tokio::test]
async fn a_path_of_ours_and_our_own_port_keep_it_from_starting() {
    let data = tempfile::tempdir().unwrap();
    let start = |paths: Value| {
        let mut config = named(Config::default(), paths);

        config.files.data = Some(data.path().join("data"));
        config.files.klipper = Some(data.path().join("klipper"));
        config.klippy.socket = Some(data.path().join("klippy.sock"));

        App::assemble(config, Registry::default(), Limits::default()).err()
    };

    for path in ["/server", "/printer/webcam", "/tiller", "/dashboard"] {
        let refused = start(json!({path: {"port": 8080}}));

        assert!(
            matches!(
                refused,
                Some(ServerError::NamedPath(NamedPathError::HidesOurs { .. }))
            ),
            "{path}"
        );
    }

    assert!(matches!(
        start(json!({"/webcam": {"port": 7125}})),
        Some(ServerError::NamedPath(NamedPathError::LeadsToUs { .. }))
    ));
    assert!(start(json!({"/webcam": {"port": 8080}, "/webcam/2": {"port": 8081}})).is_none());
}
