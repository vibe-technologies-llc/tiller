use std::sync::{Arc, LazyLock};

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, Uri, header},
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_fuzz::Tillerd;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
};

const HOST: &str = "printer.local:7125";
const SESSION: &str = "/bed/whep/";
const DOORS: [&str; 3] = [
    "POST /bed/whep HTTP/1.1",
    "POST /api/webrtc?src=bed HTTP/1.1",
    "POST /webrtc HTTP/1.1",
];

struct Bench {
    server: Tillerd,
    told: Arc<Mutex<String>>,
}

static BENCH: LazyLock<Bench> = LazyLock::new(|| {
    let runtime = Tillerd::runtime();
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let told = Arc::new(Mutex::new(String::new()));
    let mut config = Config::default();

    config.access.force_logins = true;
    config.cameras.paths = serde_json::from_value(json!({"/cam": {"port": port}})).unwrap();
    runtime.spawn(streamer(listener, told.clone()));

    let server = Tillerd::new(runtime, config);

    for (name, service, stream) in [
        ("whep", "webrtc-mediamtx", "/cam/bed"),
        ("go", "webrtc-go2rtc", "/cam/api/ws?src=bed"),
        ("pi", "webrtc-camerastreamer", "/cam/webrtc"),
    ] {
        let camera = json!({"name": name, "service": service, "stream_url": stream});
        let (status, _) = server.answer(asked(
            &server,
            Method::POST,
            "/server/webcams/item".parse().unwrap(),
            camera.to_string(),
        ));

        assert_eq!(status, StatusCode::OK);
    }

    Bench { server, told }
});

fn asked(server: &Tillerd, verb: Method, uri: Uri, body: String) -> Request<Body> {
    Request::builder()
        .method(verb)
        .uri(uri)
        .header(header::HOST, HOST)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-api-key", server.app.access().api_key().reveal())
        .body(Body::from(body))
        .unwrap()
}

async fn streamer(listener: TcpListener, told: Arc<Mutex<String>>) {
    while let Ok((mut stream, _)) = listener.accept().await {
        let mut head = Vec::new();

        while !head.ends_with(b"\r\n\r\n") {
            head.push(stream.read_u8().await.unwrap());
        }

        let head = String::from_utf8(head).unwrap();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .map_or(0, |length| length.parse().unwrap());
        let mut body = vec![0; length];

        stream.read_exact(&mut body).await.unwrap();
        assert_is_signalling(&head, str::from_utf8(&body).unwrap());

        let said = told.lock().clone();
        let location = said.lines().next().unwrap_or_default().trim();
        let answer = format!(
            "HTTP/1.1 200 OK\r\nLocation: {location}\r\nContent-Length: {}\r\n\r\n{said}",
            said.len()
        );

        stream.write_all(answer.as_bytes()).await.unwrap();
    }
}

fn assert_is_signalling(head: &str, body: &str) {
    let line = head.lines().next().unwrap();

    assert!(!head.contains("x-api-key"));

    if let Some(rest) = line.strip_prefix("DELETE ") {
        let session = rest
            .strip_prefix(SESSION)
            .and_then(|rest| rest.strip_suffix(" HTTP/1.1"))
            .unwrap();

        assert!(!session.is_empty() && !session.contains(['/', '%', '.', '?', '\\']));
        assert_eq!(body, "");

        return;
    }

    assert!(DOORS.contains(&line), "{line}");

    let description = if line == DOORS[0] {
        body.to_owned()
    } else {
        let said = serde_json::from_str::<Value>(body).unwrap();
        let fields = said.as_object().unwrap();

        assert!(
            fields
                .keys()
                .all(|key| matches!(key.as_str(), "type" | "id" | "sdp"))
        );

        if fields["type"] == "request" {
            return;
        }

        fields["sdp"].as_str().unwrap().to_owned()
    };

    let media = description.split("\nm=").skip(1).collect::<Vec<_>>();

    assert!(description.starts_with("v=0"));
    assert_ne!(media, Vec::<&str>::new());

    for section in media {
        assert!(!section.contains("\na=sendonly") && !section.contains("\na=sendrecv"));

        let section = section.to_lowercase();

        assert!(section.contains("recvonly") || section.contains("inactive"));
    }
}

pub fn check(input: &str) {
    let bench = &*BENCH;
    let mut parts = input.splitn(4, '\n');

    let mut part = || parts.next().unwrap_or_default();

    let [verb, place, answer, body] = [part(), part(), part(), part()];
    let verb = if verb == "DELETE" {
        Method::DELETE
    } else {
        Method::POST
    };
    let Ok(uri) = format!("/cam/{place}").parse::<Uri>() else {
        return;
    };

    *bench.told.lock() = if answer.is_empty() {
        body.to_owned()
    } else {
        answer.to_owned()
    };

    let request = asked(&bench.server, verb, uri, body.to_owned());
    let (status, _) = bench.server.answer(request);

    assert!(status != StatusCode::INTERNAL_SERVER_ERROR);
}
