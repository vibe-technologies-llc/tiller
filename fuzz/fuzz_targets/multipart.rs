#![no_main]

use std::sync::LazyLock;

use axum::{
    body::{Body, Bytes},
    http::{HeaderValue, Request, StatusCode, header},
};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tiller_fuzz::{Tillerd, pieces};

static TILLERD: LazyLock<Tillerd> = LazyLock::new(Tillerd::at_home);

fn send(kind: &HeaderValue, body: Body) -> (StatusCode, Bytes) {
    let request = Request::post("/server/files/upload")
        .header(header::CONTENT_TYPE, kind)
        .body(body)
        .unwrap();

    TILLERD.answer(request)
}

fn stored(answer: &(StatusCode, Bytes)) -> Option<(String, String, Vec<u8>)> {
    let (status, body) = answer;

    if *status != StatusCode::CREATED {
        assert!(status.is_client_error(), "{status}");

        return None;
    }

    let uploaded = serde_json::from_slice::<Value>(body).unwrap();
    let root = uploaded["item"]["root"].as_str().unwrap().to_owned();
    let path = uploaded["item"]["path"].as_str().unwrap().to_owned();

    let contents = TILLERD.stored(&root, &path);

    Some((root, path, contents))
}

fuzz_target!(|sent: &[u8]| {
    let Some(end) = sent.iter().position(|byte| *byte == b'\n') else {
        return;
    };
    let Ok(kind) = HeaderValue::from_bytes(&sent[..end]) else {
        return;
    };
    let form = &sent[end + 1..];

    let at_once = send(&kind, Body::from(form.to_vec()));
    let stored_at_once = stored(&at_once);

    TILLERD.empty_the_folders_written_to();

    let in_pieces = send(&kind, Tillerd::body_in_pieces(pieces(form)));
    let stored_in_pieces = stored(&in_pieces);

    TILLERD.assert_nothing_was_written_outside();
    TILLERD.empty_the_folders_written_to();

    assert_eq!(at_once.0, in_pieces.0);
    assert_eq!(stored_at_once, stored_in_pieces);
});
