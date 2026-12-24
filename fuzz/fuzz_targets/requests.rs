#![no_main]

use std::{
    collections::BTreeMap,
    num::NonZeroU16,
    sync::{Arc, LazyLock},
};

use axum::{
    body::Body,
    http::{Method, Request, Uri, header},
};
use libfuzzer_sys::fuzz_target;
use parking_lot::Mutex;
use percent_encoding::percent_decode_str;
use tiller_config::{Config, StreamerPath, StreamerSection};
use tiller_fuzz::Tillerd;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
};

const NAMED: &str = "/webcam";
const FOLDER: &str = "/cams/door";
const HEAD_END: &[u8] = b"\r\n\r\n";
const PICTURE: &[u8] =
    b"HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\r\nJPEG";
const CREDENTIALS: [&str; 3] = ["token", "access_token", "camera_token"];

type Heard = Arc<Mutex<Vec<String>>>;

static BENCH: LazyLock<(Tillerd, Heard)> = LazyLock::new(|| {
    let runtime = Tillerd::runtime();
    let heard = Heard::default();

    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();

    runtime.spawn(pretend_to_stream(listener, Arc::clone(&heard)));

    let mut config = Config::default();
    let folder = |path: &str| StreamerPath::try_from(path.to_owned()).unwrap();

    config.cameras.paths = BTreeMap::from([(
        folder(NAMED),
        StreamerSection {
            port: NonZeroU16::new(port).unwrap(),
            path: Some(folder(FOLDER)),
        },
    )]);

    (Tillerd::new(runtime, config), heard)
});

async fn pretend_to_stream(listener: TcpListener, heard: Heard) {
    while let Ok((stream, _)) = listener.accept().await {
        stream.set_zero_linger().unwrap();
        tokio::spawn(answer(stream, Arc::clone(&heard)));
    }
}

async fn answer(mut stream: TcpStream, heard: Heard) {
    let mut request = Vec::new();

    while !request.ends_with(HEAD_END) {
        let Ok(byte) = stream.read_u8().await else {
            return;
        };

        request.push(byte);
    }

    let request = String::from_utf8(request).unwrap();
    let target = request.split(' ').nth(1).unwrap().to_owned();

    heard.lock().push(target);

    let _ = stream.write_all(PICTURE).await;
    let _ = stream.read_u8().await;
}

fn assert_stays_at_the_camera(target: &str) {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let decoded = percent_decode_str(path).collect::<Vec<_>>();

    let climbs = decoded
        .split(|byte| matches!(byte, b'/' | b'\\'))
        .any(|name| name == b"..");

    assert!(path.starts_with(FOLDER) && !climbs, "{target}");

    for said in query.split('&') {
        let name = said.split('=').next().unwrap_or_default();

        assert!(!CREDENTIALS.contains(&name), "{target}");
    }
}

fuzz_target!(|asked: &[u8]| {
    let mut parts = asked.splitn(3, |byte| *byte == b'\n');
    let kind = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let body = parts.next().unwrap_or_default();

    let Ok(uri) = Uri::try_from(target) else {
        return;
    };
    let Ok(request) = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(header::CONTENT_TYPE, kind)
        .body(Body::from(body.to_vec()))
    else {
        return;
    };

    let (tillerd, heard) = &*BENCH;
    let (_, answer) = tillerd.answer(request);

    let never_served = Tillerd::NEVER_SERVED.as_bytes();

    assert!(
        !answer
            .windows(never_served.len())
            .any(|window| window == never_served)
    );
    tillerd.assert_nothing_was_written_outside();

    for target in heard.lock().drain(..) {
        assert_stays_at_the_camera(&target);
    }
});
