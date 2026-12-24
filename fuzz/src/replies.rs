use std::sync::LazyLock;

use serde_json::{Map, Value, json};

static REPLIES: LazyLock<Map<String, Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../replies.json")).unwrap());

pub fn recorded_reply(method: &str) -> Value {
    REPLIES.get(method).cloned().unwrap_or_else(|| json!("ok"))
}

pub fn every_recorded_reply() -> impl Iterator<Item = &'static Value> {
    REPLIES.values()
}
