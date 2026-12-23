use std::time::SystemTime;

use serde_json::{Map, Value, json};
use tiller_protocol::KlippyState;

use crate::{ApiError, App};

pub const DONE: &str = "ok";

pub async fn run(app: &App, script: &str) -> Result<Value, ApiError> {
    keep_in_console(app, script);

    let params = Map::from_iter([("script".to_owned(), json!(script))]);

    ask(app, "gcode/script", &params).await
}

pub async fn ask(
    app: &App,
    endpoint: &str,
    params: &Map<String, Value>,
) -> Result<Value, ApiError> {
    Ok(or_done(app.klippy().call(endpoint, params).await?))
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
        .klippy()
        .read(|snapshot| snapshot.state != KlippyState::Disconnected);

    if is_klipper_there {
        app.data_store()
            .console
            .lock()
            .command(script, SystemTime::now());
    }
}
