use std::time::SystemTime;

use serde_json::{Value, json};
use tiller_firmware::Request;
use tiller_protocol::KlippyState;

use crate::{ApiError, App};

pub const DONE: &str = "ok";

pub async fn run(app: &App, script: &str) -> Result<Value, ApiError> {
    keep_in_console(app, script);

    ask(app, Request::RunScript(script)).await
}

pub async fn ask(app: &App, request: Request<'_>) -> Result<Value, ApiError> {
    Ok(or_done(app.firmware().ask(request).await?))
}

pub fn or_done(answer: Value) -> Value {
    let is_nothing = match &answer {
        Value::Null | Value::Bool(false) => true,
        Value::Bool(true) => false,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(fields) => fields.is_empty(),
    };

    if is_nothing { json!(DONE) } else { answer }
}

fn keep_in_console(app: &App, script: &str) {
    let is_klipper_there = app
        .firmware()
        .read(|snapshot| snapshot.state != KlippyState::Disconnected);

    if is_klipper_there {
        app.data_store()
            .console
            .lock()
            .command(script, SystemTime::now());
    }
}
