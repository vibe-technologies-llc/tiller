use bytes::Bytes;
use serde_json::Value;

pub fn as_bytes(value: &Value) -> Bytes {
    match value {
        Value::Null => Bytes::new(),
        Value::String(text) => Bytes::from(text.clone()),
        other => Bytes::from(other.to_string()),
    }
}

pub fn as_value(payload: &[u8]) -> Value {
    serde_json::from_slice(payload)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(payload).into_owned()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_payload_is_written_as_moonraker_writes_it() {
        for (value, written) in [
            (json!(null), ""),
            (json!("on"), "on"),
            (json!(true), "true"),
            (json!(21.5), "21.5"),
            (json!({"a": [1]}), r#"{"a":[1]}"#),
        ] {
            assert_eq!(as_bytes(&value), written.as_bytes(), "{value}");
        }
    }

    #[test]
    fn a_payload_that_is_no_json_is_read_as_text() {
        assert_eq!(as_value(br#"{"a": 1}"#), json!({"a": 1}));
        assert_eq!(as_value(b"ON"), json!("ON"));
        assert_eq!(as_value(b""), json!(""));
    }
}
