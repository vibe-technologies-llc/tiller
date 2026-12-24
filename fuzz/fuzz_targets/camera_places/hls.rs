use std::sync::{Arc, LazyLock};

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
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
const PLAYLIST: &str = "/webcam/bed/index.m3u8";

struct Bench {
    server: Tillerd,
    signed: String,
    text: Arc<Mutex<String>>,
}

static BENCH: LazyLock<Bench> = LazyLock::new(|| {
    let runtime = Tillerd::runtime();
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let text = Arc::new(Mutex::new(String::new()));
    let mut config = Config::default();

    config.access.force_logins = true;
    config.cameras.paths = serde_json::from_value(json!({
        "/webcam": {"port": port},
        "/webcam/bed/other": {"port": port}
    }))
    .unwrap();
    runtime.spawn(streamer(listener, text.clone()));

    let server = Tillerd::new(runtime, config);
    let post = |path, credential, value: Value| {
        let request = Request::post(path)
            .header(header::HOST, HOST)
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-api-key", server.app.access().api_key().reveal())
            .header("x-access-token", credential)
            .body(Body::from(value.to_string()))
            .unwrap();
        let (status, body) = server.answer(request);

        assert_eq!(status, StatusCode::OK);
        serde_json::from_slice::<Value>(&body).unwrap()["result"].take()
    };
    let user = post(
        "/access/user",
        "",
        json!({"username": "watcher", "password": "watching"}),
    );

    let camera = post(
        "/server/webcams/item",
        user["token"].as_str().unwrap(),
        json!({
            "name": "bed", "service": "hlsstream", "stream_url": PLAYLIST
        }),
    );
    let signed = camera["webcam"]["stream_url"].as_str().unwrap().to_owned();

    assert!(signed.contains("hls_token="));

    Bench {
        server,
        signed,
        text,
    }
});

async fn streamer(listener: TcpListener, text: Arc<Mutex<String>>) {
    while let Ok((mut stream, _)) = listener.accept().await {
        let mut request = Vec::new();

        while !request.ends_with(b"\r\n\r\n") {
            request.push(stream.read_u8().await.unwrap());
        }

        let request = str::from_utf8(&request).unwrap();

        assert!(request.starts_with("GET /bed/index.m3u8 HTTP/1.1\r\n"));
        assert!(!request.contains("token"));

        let body = text.lock().clone();
        let answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.apple.mpegurl\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );

        stream.write_all(answer.as_bytes()).await.unwrap();
    }
}

pub fn check(input: &str) {
    let bench = &*BENCH;

    *bench.text.lock() = format!("#EXTM3U\n{input}");

    let request = Request::get(&bench.signed)
        .header(header::HOST, HOST)
        .body(Body::empty())
        .unwrap();
    let (status, body) = bench.server.answer(request);
    let shown = str::from_utf8(&body).unwrap();

    if status == StatusCode::BAD_GATEWAY {
        assert!(!shown.contains("hls_token="));

        return;
    }

    assert_eq!(status, StatusCode::OK);
    assert!(shown.starts_with("#EXTM3U\n"));

    for line in shown
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| !line.starts_with('#') && !line.is_empty())
    {
        let path = line.split('?').next().unwrap();

        assert!(path.starts_with("/webcam/bed/"));
        assert!(!path.starts_with("/webcam/bed/other/"));
        assert!(!path.contains(['%', '\\']));
        assert!(!path.split('/').any(|name| name == ".."));
        assert!(line.contains("hls_token="));
    }
}
