use std::{net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::{App, Limits, NamedPathError, RecentLog, Registry, ServerError};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpSocket, TcpStream},
    sync::watch,
    time::{sleep, timeout},
};
use tracing_subscriber::{EnvFilter, fmt::layer, layer::SubscriberExt as _, registry};

use crate::access::{
    bench::{Client, KEY, PATIENCE, Printer, Session, nobody_trusted},
    cameras::{
        Watching, head_at, is_kept_in, logins_forced, no_computer, signed_in, status_at, token_in,
        told, told_to, with_a_camera_and,
    },
};

const PART: &str = "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\r\nJPEG\r\n";
const STREAM: &str = "HTTP/1.0 200 OK\r\nServer: MJPG-Streamer/0.2\r\n\
                      Content-Type: multipart/x-mixed-replace;boundary=frame\r\n\r\n";
const SNAPSHOT: &str = "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\
                        Set-Cookie: session=theirs\r\nAccess-Control-Allow-Origin: *\r\n\r\nJPEG";
const PLAYLIST: &str = "#EXTM3U\r\n#EXT-X-STREAM-INF:BANDWIDTH=100\r\nlive/variant.m3u8?id=17\r\n";
const VARIANT: &str = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n\
                       #EXTINF:2,\nsegment.ts?id=17&n=9";
const HLS_HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\n";
const STORED_PLAYLIST: &str = "webcam/bed/playlist.m3u8?src=bed";
const SEGMENT: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nContent-Length: 7\r\n\r\nSEGMENT";
const HLS_KEY: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 3\r\n\r\nKEY";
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
        ("segment.ts", SEGMENT),
        ("key.bin", HLS_KEY),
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

    let playlist = [
        ("huge.m3u8", "huge"),
        ("endless.m3u8", "endless"),
        ("playlist.m3u8", PLAYLIST),
        ("variant.m3u8", VARIANT),
        ("escape.m3u8", "#EXTM3U\n../hall/segment.ts\n"),
        ("nested.m3u8", "#EXTM3U\nother/segment.ts\n"),
    ]
    .into_iter()
    .find(|(path, _)| says(path))
    .map(|(_, text)| text);

    shared.asked.lock().push(asked);

    if let Some(answer) = answer {
        let _ = stream.write_all(answer.as_bytes()).await;
    } else if let Some(body) = playlist {
        match body {
            "huge" => {
                let _ = stream
                    .write_all(format!("{HLS_HEAD}\r\n#EXTM3U\n").as_bytes())
                    .await;
                let _ = stream.write_all(&vec![b'a'; 1024 * 1024]).await;
            }

            "endless" => {
                let _ = stream
                    .write_all(format!("{HLS_HEAD}\r\n#EXTM3U\n").as_bytes())
                    .await;
                let _ = stream.read_u8().await;
            }

            _ => {
                let head = format!("{HLS_HEAD}Content-Length: {}\r\n\r\n", body.len());

                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(body.as_bytes()).await;
            }
        }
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
         &camera_token=key.17.signature&hls_token=key.17.signature.media&n=1",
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

async fn store_playlist(printer: &Printer, address: &str) {
    printer
        .with_key(
            "POST /server/webcams/item",
            json!({
                "name": "bed",
                "service": "hlsstream",
                "stream_url": address,
                "snapshot_url": SNAPSHOT_STORED,
            }),
        )
        .await;
}

async fn get(printer: &Printer, address: &str) -> (u16, Value) {
    printer.send(&format!("GET {address}"), &[], "").await
}

async fn playlist_at(printer: &Printer, address: &str) -> String {
    let (status, body) = get(printer, address).await;

    assert_eq!(status, 200);
    body.as_str().unwrap().to_owned()
}

fn key_in(media: &str) -> &str {
    media
        .split_once("URI=\"")
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
}

fn hls_token(address: &str) -> &str {
    address.split_once("hls_token=").unwrap().1
}

#[tokio::test]
async fn a_signed_in_user_watches_the_playlist_and_only_its_pieces_until_signing_out() {
    let streamer = PretendStreamer::start().await;
    let port = streamer.address.port();
    let config = named(
        logins_forced(),
        json!({
            "/webcam": {"port": port}, "/alias": {"port": port}
        }),
    );
    let printer = Printer::start(config, Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    store_playlist(&printer, STORED_PLAYLIST).await;

    let webcam = told_to(&mut client).await;
    let stream = told(&webcam, "stream_url");
    let snapshot = told(&webcam, "snapshot_url");
    let master = playlist_at(&printer, &stream).await;
    let variant = master.lines().last().unwrap();
    let media = playlist_at(&printer, variant).await;
    let segment = media.lines().last().unwrap();
    let key = key_in(&media);
    let reload = format!("{variant}&_HLS_msn=10&_HLS_part=2&_HLS_skip=v2");

    let piece = printer
        .send(&format!("GET {segment}"), &[("referer", &stream)], "")
        .await;

    assert_eq!(piece, (200, json!("SEGMENT")));
    assert_eq!(get(&printer, key).await, (200, json!("KEY")));
    assert_eq!(playlist_at(&printer, &reload).await, media);
    assert_eq!(
        streamer.lines_asked(),
        [
            "GET /bed/playlist.m3u8?src=bed HTTP/1.1",
            "GET /bed/live/variant.m3u8?id=17 HTTP/1.1",
            "GET /bed/live/segment.ts?id=17&n=9 HTTP/1.1",
            "GET /bed/live/key.bin HTTP/1.1",
            "GET /bed/live/variant.m3u8?id=17&_HLS_msn=10&_HLS_part=2&_HLS_skip=v2 HTTP/1.1"
        ]
    );

    client.ask(POST, webcam).await.unwrap();

    assert_eq!(stored_as(&printer, "bed").await.0, STORED_PLAYLIST);

    let watched = [&*stream, variant, segment, key];

    for address in watched {
        let plain = address
            .split("hls_token=")
            .next()
            .unwrap()
            .trim_end_matches(['?', '&']);

        assert_eq!(get(&printer, plain).await.0, 401);
        assert!(
            streamer
                .asked()
                .iter()
                .all(|request| !request.contains(hls_token(address))
                    && !request.contains("token")
                    && !request.contains("referer"))
        );
    }

    for changed in [
        stream.replace("src=bed", "src=hall"),
        stream.replace("hls_token=", "camera_token="),
        stream.replace(hls_token(&stream), token_in(&snapshot)),
        snapshot.replace(token_in(&snapshot), hls_token(key)),
        variant.replace("/webcam/", "/alias/"),
        variant.replace("/bed/", "/hall/"),
        segment.replace("/live/", "/../"),
        segment.replace("/live/", "/%2e%2e/"),
        segment.replace("n=9", "n=10"),
        segment.replace(".media", ".key"),
        format!("{variant}&action=command"),
        format!("{variant}&_HLS_msn=1%26action=command"),
        format!("{segment}&_HLS_part=1"),
    ] {
        assert_eq!(get(&printer, &changed).await.0, 401);
    }

    assert_eq!(
        printer
            .with_token("POST /access/logout", &ada.token)
            .await
            .0,
        200
    );

    for address in watched {
        assert_eq!(get(&printer, address).await.0, 401);
    }

    assert_eq!(streamer.asked().len(), 5);
}

#[tokio::test]
async fn an_hls_playlist_is_unchanged_when_no_login_is_needed() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(Config::default()), Limits::default()).await;

    store_playlist(&printer, STORED_PLAYLIST).await;

    let mut client = printer.connect().await;

    let webcam = told_to(&mut client).await;

    assert_eq!(told(&webcam, "stream_url"), STORED_PLAYLIST);
    assert_eq!(
        playlist_at(&printer, "/webcam/bed/playlist.m3u8?src=bed").await,
        PLAYLIST
    );
    assert_eq!(
        playlist_at(&printer, "/webcam/bed/live/variant.m3u8?id=17").await,
        VARIANT
    );
}

#[tokio::test]
async fn a_playlist_that_never_ends_is_too_large_or_leaves_its_folder_is_refused() {
    let streamer = PretendStreamer::start().await;
    let port = streamer.address.port();
    let config = named(
        logins_forced(),
        json!({
            "/webcam": {"port": port}, "/webcam/bed/other": {"port": port}
        }),
    );
    let limits = Limits {
        camera_picture: Duration::from_millis(300),
        ..Limits::default()
    };

    let printer = Printer::start(config, limits).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    for (name, expected) in [
        ("huge", 502),
        ("endless", 504),
        ("escape", 502),
        ("nested", 502),
        ("segment.ts", 502),
    ] {
        store_playlist(&printer, &format!("/webcam/bed/{name}.m3u8")).await;

        let stream = told(&told_to(&mut client).await, "stream_url");
        let (status, body) = get(&printer, &stream).await;

        assert_eq!(status, expected, "{name}");
        assert!(!body.to_string().contains(hls_token(&stream)));
    }
}

#[tokio::test]
async fn every_piece_ends_with_the_first_playlist_and_a_new_address_is_told_in_time() {
    let streamer = PretendStreamer::start().await;
    let limits = Limits {
        camera_addresses_last: Duration::from_secs(1),
        look_at_camera_addresses_every: Duration::from_millis(10),
        ..Limits::default()
    };

    let printer = Printer::start(streamer.at_webcam(logins_forced()), limits).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    store_playlist(&printer, STORED_PLAYLIST).await;

    let stream = told(&told_to(&mut client).await, "stream_url");
    let master = playlist_at(&printer, &stream).await;
    let variant = master.lines().last().unwrap();
    let media = playlist_at(&printer, variant).await;
    let segment = media.lines().last().unwrap();

    let next = timeout(PATIENCE, async {
        loop {
            let change = client.hears("notify_webcams_changed").await;
            let next = told(&change[0]["webcams"][0], "stream_url");

            if next != stream && status_at(&stream).await == 401 {
                return next;
            }
        }
    })
    .await
    .unwrap();

    assert_eq!(status_at(&next).await, 200);
    assert_eq!(get(&printer, variant).await.0, 401);
    assert_eq!(get(&printer, segment).await.0, 401);
    assert_eq!(get(&printer, key_in(&media)).await.0, 401);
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

const STREAM_STORED: &str = "/webcam/?action=stream";
const SNAPSHOT_STORED: &str = "/webcam/?action=snapshot";
const POST: &str = "server.webcams.post_item";

async fn with_a_door_at(printer: &Printer) {
    store_a_door(printer, STREAM_STORED, SNAPSHOT_STORED).await;
}

async fn store_a_door(printer: &Printer, stream: &str, snapshot: &str) {
    printer
        .with_key(
            "POST /server/webcams/item",
            json!({"name": "door", "stream_url": stream, "snapshot_url": snapshot}),
        )
        .await;
}

async fn stored_as(printer: &Printer, name: &str) -> (String, String) {
    let listed = printer
        .with_key("GET /server/webcams/list", json!({}))
        .await;
    let webcam = listed["webcams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|webcam| webcam["name"] == name)
        .unwrap();

    (told(webcam, "stream_url"), told(webcam, "snapshot_url"))
}

async fn ada_told_of_a_door(printer: &Printer) -> (Session, Client, Value) {
    let ada = printer.create("ada").await;
    let mut client = signed_in(printer, &ada).await;

    with_a_door_at(printer).await;

    let webcam = told_to(&mut client).await;

    (ada, client, webcam)
}

#[tokio::test]
async fn a_signed_in_user_is_told_an_address_that_shows_a_streamers_camera_until_signing_out() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(logins_forced()), Limits::default()).await;
    let (ada, _client, webcam) = ada_told_of_a_door(&printer).await;

    let stream = told(&webcam, "stream_url");
    let snapshot = told(&webcam, "snapshot_url");

    assert!(stream.starts_with(&at(&printer, "/webcam/?action=stream&camera_token=")));
    assert_eq!(status_at(&at(&printer, SNAPSHOT_STORED)).await, 401);

    for behind in ["", "&bypassCache=1766500000000", "&at=1", "?2"] {
        assert_eq!(status_at(&format!("{snapshot}{behind}")).await, 200);
    }

    let (_, settings) = printer.with_token("GET /api/settings", &ada.token).await;
    let for_octoprint = settings["webcam"]["streamUrl"].as_str().unwrap();

    assert_eq!(status_at(for_octoprint).await, 200);

    streamer.is_watched_by(0).await;

    let mut watching = Watching::at(&stream).await;

    watching.sees(PART).await;
    streamer.is_watched_by(1).await;

    assert!(
        streamer
            .asked()
            .iter()
            .all(|asked| !asked.contains("token") && !asked.contains(token_in(&stream)))
    );
    assert_eq!(
        streamer.lines_asked()[..4],
        ["GET /?action=snapshot HTTP/1.1"; 4]
    );

    let (status, _) = printer.with_token("POST /access/logout", &ada.token).await;

    assert_eq!(status, 200);

    watching.until_cut_off().await;
    streamer.is_watched_by(0).await;

    assert_eq!(status_at(&stream).await, 401);
    assert_eq!(status_at(&snapshot).await, 401);
}

#[tokio::test]
async fn the_address_of_a_streamers_camera_opens_nothing_else() {
    let streamer = PretendStreamer::start().await;
    let config = named(
        logins_forced(),
        json!({
            "/webcam": {"port": streamer.address.port()},
            "/garden": {"port": streamer.address.port(), "path": "/garden"},
        }),
    );
    let (_programs, printer, uid) = with_a_camera_and(config, Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    with_a_door_at(&printer).await;

    let listed = client.ask("server.webcams.list", json!({})).await.unwrap();
    let of = |name: &str| {
        listed["webcams"]
            .as_array()
            .unwrap()
            .iter()
            .find(|webcam| (webcam["name"] == "door") == (name == "door"))
            .unwrap()
    };
    let snapshot = told(of("door"), "snapshot_url");
    let token = token_in(&snapshot);
    let of_ours = told(of("ours"), "snapshot_url");

    assert_eq!(status_at(&snapshot).await, 200);
    assert_eq!(status_at(&of_ours).await, 200);

    let mut altered = token.to_owned();

    let last = altered.pop().unwrap();

    altered.insert(altered.len() - 1, if last == 'x' { 'y' } else { 'x' });

    let asked_before = streamer.asked().len();

    for path in [
        format!("/webcam/?action=snapshot&camera_token={altered}"),
        format!("/webcam/?action=stream&camera_token={token}"),
        format!("/webcam/?action=snapshot&action=stream&camera_token={token}"),
        format!("/webcam/?camera_token={token}&action=snapshot"),
        format!("/webcam/other?action=snapshot&camera_token={token}"),
        format!("/garden/?action=snapshot&camera_token={token}"),
        format!(
            "/webcam/?action=snapshot&camera_token={}",
            token_in(&of_ours)
        ),
        format!("/webcam/?action=snapshot&token={token}"),
        format!("/webcam/?action=snapshot&access_token={token}"),
        format!("/tiller/camera/{uid}?action=snapshot&camera_token={token}"),
        format!("/server/webcams/list?action=snapshot&camera_token={token}"),
    ] {
        assert_eq!(status_at(&at(&printer, &path)).await, 401, "{path}");
    }

    assert_eq!(streamer.asked().len(), asked_before);
}

#[tokio::test]
async fn the_address_of_a_streamers_camera_ends_with_its_age_and_the_next_is_told_before() {
    let streamer = PretendStreamer::start().await;
    let limits = Limits {
        camera_addresses_last: Duration::from_secs(1),
        look_at_camera_addresses_every: Duration::from_millis(10),
        ..Limits::default()
    };

    let printer = Printer::start(streamer.at_webcam(logins_forced()), limits).await;
    let (_ada, mut client, webcam) = ada_told_of_a_door(&printer).await;
    let stream = told(&webcam, "stream_url");

    let mut watching = Watching::at(&stream).await;

    watching.sees(PART).await;

    let next = timeout(PATIENCE, async {
        loop {
            let change = client.hears("notify_webcams_changed").await;
            let next = told(&change[0]["webcams"][0], "stream_url");

            if next != stream {
                return next;
            }
        }
    })
    .await
    .unwrap();

    assert_eq!(status_at(&next).await, 200);

    watching.until_cut_off().await;

    assert_eq!(status_at(&stream).await, 401);
}

#[tokio::test]
async fn only_an_address_that_surely_leads_here_is_told_with_a_token() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(logins_forced()), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let local = at(&printer, "/webcam/?action=stream");

    store_a_door(&printer, &local, &local).await;

    let webcam = told_to(&mut client).await;

    assert!(told(&webcam, "stream_url").contains("camera_token="));
    assert!(told(&webcam, "snapshot_url").contains("camera_token="));

    client.ask(POST, webcam).await.unwrap();

    assert_eq!(
        stored_as(&printer, "door").await,
        (local.clone(), local.clone())
    );

    for elsewhere in [
        &local.replace("http://", "https://"),
        "http://127.0.0.1/webcam/?action=stream",
        "http://127.0.0.1:7125/webcam/?action=stream",
        "http://localhost:7125/webcam/?action=stream",
        "http://printer.local:7125/webcam/?action=stream",
        "/webcam2/?action=stream",
        "//webcam/?action=stream",
        "/webcam/../server/info",
        "http://camera.lan/webcam/?action=stream",
        "",
    ] {
        store_a_door(&printer, elsewhere, elsewhere).await;

        let webcam = told_to(&mut client).await;

        assert_eq!(told(&webcam, "stream_url"), elsewhere);
        assert_eq!(told(&webcam, "snapshot_url"), elsewhere);
    }

    for service in ["webrtc-go2rtc", "iframe"] {
        printer
            .with_key(
                "POST /server/webcams/item",
                json!({
                    "name": "door",
                    "service": service,
                    "stream_url": STREAM_STORED,
                    "snapshot_url": SNAPSHOT_STORED,
                }),
            )
            .await;

        let webcam = told_to(&mut client).await;

        assert_eq!(told(&webcam, "stream_url"), STREAM_STORED);
        assert_eq!(status_at(&told(&webcam, "snapshot_url")).await, 200);
    }
}

#[tokio::test]
async fn whoever_needs_no_login_is_told_the_address_of_a_streamers_camera_as_it_was_written() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(Config::default()), Limits::default()).await;
    let (_ada, _client, to_ada_at_home) = ada_told_of_a_door(&printer).await;
    let mut trusted = printer.connect().await;

    for webcam in [to_ada_at_home, told_to(&mut trusted).await] {
        assert_eq!(told(&webcam, "stream_url"), STREAM_STORED);
        assert_eq!(told(&webcam, "snapshot_url"), SNAPSHOT_STORED);
    }

    let (_, settings) = printer.send("GET /api/settings", &[], "").await;

    assert_eq!(settings["webcam"]["streamUrl"], STREAM_STORED);
}

#[tokio::test]
async fn through_a_tunnel_the_address_of_a_streamers_camera_is_told_with_https() {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_webcam(logins_forced()), Limits::default()).await;
    let (ada, _client, _) = ada_told_of_a_door(&printer).await;

    let plain = at(&printer, "/webcam/?action=snapshot");
    let secure = plain.replacen("http://", "https://", 1);

    store_a_door(&printer, &plain, &secure).await;

    let (_, listed) = printer
        .send(
            "GET /server/webcams/list",
            &[
                ("authorization", &format!("Bearer {}", ada.token)),
                ("x-forwarded-proto", "https"),
            ],
            "",
        )
        .await;
    let snapshot = told(&listed["result"]["webcams"][0], "snapshot_url");
    let here = snapshot.replacen("https://", "http://", 1);

    assert_eq!(told(&listed["result"]["webcams"][0], "stream_url"), plain);
    assert!(snapshot.starts_with(&format!("{secure}&camera_token=")));
    assert_eq!(status_at(&here).await, 200);
}

#[tokio::test]
async fn an_address_of_a_streamers_camera_written_back_is_stored_as_the_owner_wrote_it() {
    let log = RecentLog::default();

    tracing::subscriber::set_global_default(
        registry()
            .with(EnvFilter::new("info,tiller_server=trace"))
            .with(layer().with_ansi(false).with_writer(log.clone())),
    )
    .unwrap();

    let streamer = PretendStreamer::start().await;
    let host = no_computer().with_log(log.clone());

    let printer =
        Printer::start_on(host, streamer.at_webcam(logins_forced()), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let stored = ("webcam/?action=stream#now", " /webcam/?src=rtsp://bed/a");

    store_a_door(&printer, stored.0, stored.1).await;

    let webcam = told_to(&mut client).await;
    let stream = told(&webcam, "stream_url");
    let snapshot = told(&webcam, "snapshot_url");
    let token = token_in(&snapshot).to_owned();
    let (key_and_end, signature) = token.rsplit_once('.').unwrap();
    let here = printer.address.to_string();

    assert_eq!(status_at(&snapshot).await, 200);

    for changed in [
        (here.as_str(), here.as_str()),
        (here.as_str(), "printer.local"),
        ("http://", "https://"),
        (signature, "altered"),
        (key_and_end, "gone.1"),
    ] {
        let mut written = webcam.clone();

        written["stream_url"] = json!(stream.replace(changed.0, changed.1));
        written["snapshot_url"] = json!(snapshot.replace(changed.0, changed.1));

        client.ask(POST, written).await.unwrap();

        assert_eq!(
            stored_as(&printer, "door").await,
            (stored.0.to_owned(), stored.1.to_owned()),
            "{changed:?}"
        );
    }

    client
        .ask(
            POST,
            json!({"name": "copy", "stream_url": stream, "snapshot_url": format!("{snapshot}&n=1")}),
        )
        .await
        .unwrap();

    assert_eq!(
        stored_as(&printer, "copy").await,
        (
            stored.0.to_owned(),
            "/webcam/?src=rtsp://bed/a&n=1".to_owned()
        )
    );

    for elsewhere in [
        "http://camera.lan/webcam/?action=stream&camera_token=theirs",
        "http://camera.lan/webcam/?action=stream",
        "/webcam2/?camera_token=theirs",
        "/webcam/?action=stream&n=2",
    ] {
        client
            .ask(POST, json!({"name": "door", "stream_url": elsewhere}))
            .await
            .unwrap();

        assert_eq!(stored_as(&printer, "door").await.0, elsewhere);
    }

    let moved = stream.replace("/webcam/", "/webcam2/");

    client
        .ask(POST, json!({"name": "door", "stream_url": moved}))
        .await
        .unwrap();

    assert_eq!(
        stored_as(&printer, "door").await.0,
        at(&printer, "/webcam2/?action=stream#now")
    );

    let listed = client
        .ask(
            POST,
            json!({"name": "bed", "service": "hlsstream", "stream_url": STORED_PLAYLIST}),
        )
        .await
        .unwrap();
    let bed = &listed["webcam"];
    let playlist = told(bed, "stream_url");
    let master = playlist_at(&printer, &playlist).await;
    let variant = master.lines().last().unwrap();

    client.ask(POST, bed.clone()).await.unwrap();

    let written = String::from_utf8(log.text().unwrap()).unwrap();

    for address in [&*playlist, variant] {
        assert!(!is_kept_in(&printer.at(""), hls_token(address)));
        assert!(!written.contains(hls_token(address)));
    }

    assert!(!is_kept_in(&printer.at(""), signature));
    assert!(written.contains("a client connected"), "{written}");
    assert!(!written.contains(signature), "{written}");
}
