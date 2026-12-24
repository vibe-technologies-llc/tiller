#![no_main]

use std::sync::LazyLock;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use libfuzzer_sys::{Corpus, fuzz_target};
use serde_json::Value;
use tiller_fuzz::Tillerd;

const ONLY_LOOK: [&str; 16] = [
    "machine.system_info",
    "printer.info",
    "printer.objects.list",
    "printer.objects.query",
    "server.config",
    "server.database.list",
    "server.files.get_directory",
    "server.files.list",
    "server.files.metadata",
    "server.files.roots",
    "server.gcode_store",
    "server.history.list",
    "server.info",
    "server.job_queue.status",
    "server.temperature_store",
    "server.webcams.list",
];

static TILLERD: LazyLock<Tillerd> = LazyLock::new(Tillerd::at_home);

fn requests_in(message: &[u8]) -> Vec<Value> {
    match serde_json::from_slice(message) {
        Ok(Value::Array(requests)) => requests,
        Ok(request) => vec![request],
        Err(_) => Vec::new(),
    }
}

fn changes_something(request: &Value) -> bool {
    request["method"].as_str().is_some_and(|method| {
        TILLERD.app.registry().find(method).is_ok() && !ONLY_LOOK.contains(&method)
    })
}

fn awaits_an_answer(request: &Value) -> bool {
    !request["id"].is_null() && request["jsonrpc"] == "2.0" && request["method"].is_string()
}

fn assert_fits(answers: &[Value], requests: &[Value]) {
    for answer in answers {
        let id = &answer["id"];

        assert_eq!(answer["jsonrpc"], "2.0");
        assert_ne!(
            answer.get("result").is_some(),
            answer.get("error").is_some()
        );
        assert!(id.is_null() || requests.iter().any(|request| request["id"] == *id));
    }

    for request in requests.iter().filter(|request| awaits_an_answer(request)) {
        assert!(answers.iter().any(|answer| answer["id"] == request["id"]));
    }

    assert!(answers.len() <= requests.len().max(1));
}

fuzz_target!(|message: &[u8]| -> Corpus {
    let requests = requests_in(message);

    if requests.iter().any(changes_something) {
        return Corpus::Reject;
    }

    let request = Request::post("/server/jsonrpc")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(message.to_vec()))
        .unwrap();

    let (status, body) = TILLERD.answer(request);

    assert_eq!(status, StatusCode::OK);

    let answers = if body.is_empty() {
        Vec::new()
    } else {
        requests_in(&body)
    };

    assert_fits(&answers, &requests);

    Corpus::Keep
});
