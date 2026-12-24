use std::{net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::Limits;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    time::timeout,
};

use crate::access::{
    bench::{KEY, PATIENCE, Printer},
    cameras::logins_forced,
};

const RECEIVES: &str = "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n\
                        m=video 9 UDP/TLS/RTP/SAVPF 96\r\na=recvonly\r\n";
const SENDS: &str = "v=0\r\no=- 2 2 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\n\
                     m=video 9 UDP/TLS/RTP/SAVPF 96\r\na=sendonly\r\n";
const SESSION: &str = "5b0c7a1e-0f7c-4e8c-9f0e-2b6d3a4c5e6f";

struct PretendStreamer {
    address: SocketAddr,
    heard: Arc<Mutex<Vec<String>>>,
}

impl PretendStreamer {
    async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let heard = Arc::<Mutex<Vec<String>>>::default();

        let hearing = heard.clone();

        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, hearing.clone()));
            }
        });

        Self { address, heard }
    }

    fn at_cam(&self, mut config: Config) -> Config {
        config.cameras.paths =
            serde_json::from_value(json!({"/cam": {"port": self.address.port()}})).unwrap();
        config
    }

    fn heard(&self) -> Vec<String> {
        self.heard.lock().clone()
    }
}

async fn answer(mut stream: TcpStream, heard: Arc<Mutex<Vec<String>>>) {
    let mut asked = Vec::new();

    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(stream.read_u8().await.unwrap());
    }

    let request = String::from_utf8(asked).unwrap();
    let length = request
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .map_or(0, |length| length.parse().unwrap());
    let mut body = vec![0; length];

    stream.read_exact(&mut body).await.unwrap();

    let body = String::from_utf8(body).unwrap();
    let line = request.lines().next().unwrap().to_owned();

    heard.lock().push(format!("{request}{body}"));

    let says = |known: &str| line.contains(known);
    let offers = json!({
        "type": "offer", "id": "a1", "sdp": SENDS, "keepAlive": true,
        "iceServers": [{"urls": "stun:elsewhere.lan"}]
    });
    let answers = json!({"type": "answer", "sdp": SENDS});

    let (status, extra, said) = if line.starts_with("DELETE") {
        ("200 OK", String::new(), String::new())
    } else if says("silent") {
        let _ = stream.read_u8().await;

        return;
    } else if says("refuses") {
        ("404 Not Found", String::new(), "no such camera".to_owned())
    } else if says("babbles") {
        ("201 Created", String::new(), "<html></html>".to_owned())
    } else if says("floods") {
        ("201 Created", String::new(), "v=0\r\n".repeat(20_000))
    } else if says("nameless") {
        ("201 Created", String::new(), SENDS.to_owned())
    } else if says("/whep") {
        (
            "201 Created",
            format!("Location: /bed/whep/{SESSION}\r\nLink: <stun:x>; rel=\"ice-server\"\r\n"),
            SENDS.to_owned(),
        )
    } else if says("/api/webrtc") {
        ("200 OK", String::new(), answers.to_string())
    } else if body.contains("request") {
        ("200 OK", String::new(), offers.to_string())
    } else {
        ("200 OK", String::new(), "{}".to_owned())
    };

    let answer = format!(
        "HTTP/1.1 {status}\r\n{extra}Set-Cookie: session=theirs\r\n\
         Access-Control-Allow-Origin: *\r\nContent-Length: {}\r\n\r\n{said}",
        said.len()
    );

    let _ = stream.write_all(answer.as_bytes()).await;
}

async fn store(printer: &Printer, name: &str, service: &str, stream: &str) {
    printer
        .with_key(
            "POST /server/webcams/item",
            json!({"name": name, "service": service, "stream_url": stream}),
        )
        .await;
}

async fn with_cameras(config: Config, limits: Limits) -> (PretendStreamer, Printer) {
    let streamer = PretendStreamer::start().await;
    let printer = Printer::start(streamer.at_cam(config), limits).await;

    for (name, service, stream) in [
        ("whep", "webrtc-mediamtx", "/cam/bed/"),
        (
            "go",
            "webrtc-go2rtc",
            "/cam/stream.html?src=bed&mode=webrtc",
        ),
        ("pi", "webrtc-camerastreamer", "/cam/webrtc"),
        ("still", "mjpegstreamer", "/cam/still"),
    ] {
        store(&printer, name, service, stream).await;
    }

    (streamer, printer)
}

fn offer() -> String {
    json!({"type": "offer", "sdp": RECEIVES}).to_string()
}

async fn whole_answer(printer: &Printer, line: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(printer.address).await.unwrap();
    let mut answer = String::new();
    let asked = format!(
        "{line} HTTP/1.1\r\nhost: {}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
        printer.address,
        body.len()
    );

    stream.write_all(asked.as_bytes()).await.unwrap();
    timeout(PATIENCE, stream.read_to_string(&mut answer))
        .await
        .unwrap()
        .unwrap();

    answer
}

#[tokio::test]
async fn a_session_of_whep_is_made_and_ended_through_a_named_path() {
    let (streamer, printer) = with_cameras(Config::default(), Limits::default()).await;

    let made = whole_answer(&printer, "POST /cam/bed/whep", RECEIVES).await;
    let (head, sdp) = made.split_once("\r\n\r\n").unwrap();

    assert!(head.starts_with("HTTP/1.1 201"), "{head}");
    assert!(
        head.contains(&format!("location: /cam/bed/whep/{SESSION}")),
        "{head}"
    );
    assert!(head.contains("content-type: application/sdp"), "{head}");
    assert_eq!(sdp, SENDS);

    for theirs in ["set-cookie", "link", "access-control"] {
        assert!(!head.contains(theirs), "{head}");
    }

    let ended = whole_answer(&printer, &format!("DELETE /cam/bed/whep/{SESSION}"), "").await;

    assert!(ended.starts_with("HTTP/1.1 204"), "{ended}");

    let ours = format!(
        "host: {}\r\nuser-agent: tillerd/{}\r\naccept: */*\r\nconnection: close\r\n",
        streamer.address,
        env!("CARGO_PKG_VERSION")
    );

    assert_eq!(
        streamer.heard(),
        [
            format!(
                "POST /bed/whep HTTP/1.1\r\n{ours}content-type: application/sdp\r\n\
                 content-length: {}\r\n\r\n{RECEIVES}",
                RECEIVES.len()
            ),
            format!("DELETE /bed/whep/{SESSION} HTTP/1.1\r\n{ours}\r\n"),
        ]
    );
}

#[tokio::test]
async fn both_kinds_of_json_pass_with_nothing_but_the_connection_in_them() {
    let (streamer, printer) = with_cameras(Config::default(), Limits::default()).await;

    let request = json!({
        "type": "request", "keepAlive": true, "iceServers": [{"urls": "turn:elsewhere.lan"}]
    });
    let answer = json!({"type": "answer", "id": "a1", "sdp": RECEIVES, "more": 1});

    let (_, offered) = printer.ask("POST /cam/webrtc", &[], request).await;
    let (status, taken) = printer.ask("POST /cam/webrtc", &[], answer).await;
    let (_, answered) = printer
        .send("POST /cam/api/webrtc?src=bed", &[], &offer())
        .await;

    assert_eq!(offered, json!({"type": "offer", "id": "a1", "sdp": SENDS}));
    assert_eq!((status, taken), (200, json!({})));
    assert_eq!(answered, json!({"type": "answer", "sdp": SENDS}));

    let heard = streamer.heard();
    let bodies = heard
        .iter()
        .map(|heard| heard.split_once("\r\n\r\n").unwrap().1)
        .map(|body| serde_json::from_str::<Value>(body).unwrap())
        .collect::<Vec<_>>();

    assert_eq!(
        bodies,
        [
            json!({"type": "request"}),
            json!({"type": "answer", "id": "a1", "sdp": RECEIVES}),
            json!({"type": "offer", "sdp": RECEIVES}),
        ]
    );
    assert!(heard[2].starts_with("POST /api/webrtc?src=bed HTTP/1.1\r\n"));
}

#[tokio::test]
async fn nothing_else_is_said_to_a_streamer() {
    let (streamer, printer) = with_cameras(Config::default(), Limits::default()).await;
    let offer = offer();
    let sending = offer.replace("recvonly", "sendonly");
    let too_long = json!({"type": "offer", "sdp": RECEIVES.repeat(1000)}).to_string();

    for (line, body, refused) in [
        ("POST /cam/api/webrtc?dst=bed", &*offer, 405),
        ("POST /cam/api/webrtc?src=bed&dst=bed", &offer, 405),
        ("POST /cam/api/webrtc?src=hall", &offer, 405),
        ("POST /cam/api/config", &offer, 405),
        ("POST /cam/api/webrtc/../config?src=bed", &offer, 404),
        ("POST /cam/still", &offer, 405),
        ("POST /cam", &offer, 405),
        ("PUT /cam/api/webrtc?src=bed", &offer, 405),
        ("PATCH /cam/bed/whep", &offer, 405),
        ("DELETE /cam/api/webrtc?src=bed", "", 405),
        ("DELETE /cam/webrtc/a1", "", 405),
        ("DELETE /cam/bed/whep", "", 405),
        ("DELETE /cam/bed/whep/a%2f..", "", 405),
        ("DELETE /cam/still/a1", "", 405),
        ("POST /cam/api/webrtc?src=bed", &sending, 400),
        ("POST /cam/api/webrtc?src=bed", "{}", 400),
        ("POST /cam/api/webrtc?src=bed", "", 400),
        ("POST /cam/api/webrtc?src=bed", &too_long, 413),
        ("POST /cam/webrtc", &offer, 400),
        ("POST /cam/bed/whep", &offer, 400),
        ("POST /cam/bed/whep", SENDS, 400),
    ] {
        let (status, _) = printer.send(line, &[], body).await;

        assert_eq!(status, refused, "{line} {body:.60}");
    }

    assert_eq!(streamer.heard(), Vec::<String>::new());
}

#[tokio::test]
async fn a_streamer_that_refuses_is_silent_or_babbles_is_told_apart() {
    let limits = Limits {
        camera_picture: Duration::from_millis(300),
        ..Limits::default()
    };
    let (_streamer, printer) = with_cameras(Config::default(), limits).await;

    for (name, status) in [
        ("refuses", 502),
        ("babbles", 502),
        ("floods", 502),
        ("nameless", 502),
        ("silent", 504),
    ] {
        store(&printer, name, "webrtc-mediamtx", &format!("/cam/{name}")).await;

        let line = format!("POST /cam/{name}/whep");
        let (answered, said) = printer.send(&line, &[], RECEIVES).await;

        assert_eq!(answered, status, "{name} {said}");
        assert!(!said.to_string().contains("html"), "{said}");
        assert!(!said.to_string().contains("no such camera"), "{said}");
    }
}

#[tokio::test]
async fn whoever_may_not_come_in_says_nothing_and_no_login_reaches_the_streamer() {
    let (streamer, printer) = with_cameras(logins_forced(), Limits::default()).await;
    let ada = printer.create("ada").await;
    let once = printer.one_shot_token().await;

    for line in [
        "POST /cam/api/webrtc?src=bed",
        "POST /cam/api/webrtc?src=bed&camera_token=k.1.s",
        "DELETE /cam/bed/whep/a1",
    ] {
        assert_eq!(printer.send(line, &[], &offer()).await.0, 401, "{line}");
    }

    let foreign = [("origin", "http://elsewhere.lan"), ("x-api-key", KEY)];
    let (status, _) = printer
        .send("POST /cam/api/webrtc?src=bed", &foreign, &offer())
        .await;

    assert_eq!(status, 403);
    assert_eq!(streamer.heard(), Vec::<String>::new());

    let bearer = format!("Bearer {}", ada.token);
    let headers = [
        ("authorization", &*bearer),
        ("x-api-key", KEY),
        ("cookie", "CF_Authorization=signed"),
        ("x-forwarded-for", "192.168.1.7"),
    ];
    let line = format!("POST /cam/api/webrtc?src=bed&token={once}");

    let (by_header, _) = printer
        .send("POST /cam/api/webrtc?src=bed", &headers, &offer())
        .await;
    let (by_token, _) = printer.send(&line, &[], &offer()).await;
    let (again, _) = printer.send(&line, &[], &offer()).await;

    assert_eq!((by_header, by_token, again), (200, 200, 401));

    let heard = streamer.heard();

    assert_eq!(heard.len(), 2);

    for heard in heard {
        for secret in [&*once, &ada.token, KEY, "signed", "192.168.1.7", "token"] {
            assert!(!heard.contains(secret), "{heard}");
        }
    }
}

#[tokio::test]
async fn signalling_takes_a_place_among_the_streams_passed_on() {
    let limits = Limits {
        streams_passed_on: 0,
        ..Limits::default()
    };
    let (streamer, printer) = with_cameras(Config::default(), limits).await;

    let (status, _) = printer.send("POST /cam/bed/whep", &[], RECEIVES).await;

    assert_eq!(status, 503);
    assert_eq!(streamer.heard(), Vec::<String>::new());
}
