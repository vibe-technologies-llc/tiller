use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tiller_firmware::FirmwareError;

use crate::KlippyError;

const NOT_IN_JSON: [&[u8]; 3] = [b"-Infinity", b"Infinity", b"NaN"];

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Update {
    Status,
    Output,
    RemoteMethod(String),
}

#[derive(Debug, Serialize)]
pub struct Template {
    pub update: Update,
}

#[derive(Debug, Deserialize)]
struct Refusal {
    message: String,
}

#[derive(Debug, Deserialize)]
struct RawMessage {
    id: Option<u64>,
    #[serde(default)]
    result: Value,
    error: Option<Refusal>,
    update: Option<Update>,
    #[serde(default)]
    params: Map<String, Value>,
}

#[derive(Debug)]
pub enum Message {
    Reply {
        id: u64,
        outcome: Result<Value, FirmwareError>,
    },
    Update {
        update: Update,
        params: Map<String, Value>,
    },
    Unknown,
}

impl Message {
    pub fn read(bytes: &[u8]) -> Result<Self, KlippyError> {
        let raw: RawMessage = serde_json::from_slice(bytes)
            .or_else(|_| serde_json::from_slice(&without_non_finite_numbers(bytes)))?;

        Ok(match raw {
            RawMessage {
                update: Some(update),
                params,
                ..
            } => Self::Update { update, params },

            RawMessage {
                id: Some(id),
                error: Some(Refusal { message }),
                ..
            } => Self::Reply {
                id,
                outcome: Err(FirmwareError::Refused { message }),
            },

            RawMessage {
                id: Some(id),
                result,
                ..
            } => Self::Reply {
                id,
                outcome: Ok(result),
            },

            _ => Self::Unknown,
        })
    }
}

fn without_non_finite_numbers(bytes: &[u8]) -> Vec<u8> {
    let mut clean = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    let mut is_in_text = false;

    while let Some((&byte, after)) = rest.split_first() {
        if is_in_text && byte == b'\\' {
            let escape = rest.len().min(2);

            clean.extend_from_slice(&rest[..escape]);
            rest = &rest[escape..];
            continue;
        }

        if !is_in_text && let Some(word) = NOT_IN_JSON.iter().find(|word| rest.starts_with(word)) {
            clean.extend_from_slice(b"null");
            rest = &rest[word.len()..];
            continue;
        }

        is_in_text ^= byte == b'"';
        clean.push(byte);
        rest = after;
    }

    clean
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn result_of(text: &str) -> Value {
        match Message::read(text.as_bytes()).unwrap() {
            Message::Reply { outcome, .. } => outcome.unwrap(),
            other => panic!("{other:?} is not a reply"),
        }
    }

    #[test]
    fn the_numbers_python_writes_that_json_lacks_are_read_as_null() {
        let result =
            result_of(r#"{"id": 1, "result": [NaN, -Infinity, Infinity, "NaN \" NaN", 1.5]}"#);

        assert_eq!(result, json!([null, null, null, "NaN \" NaN", 1.5]));
    }

    #[test]
    fn a_refusal_keeps_the_words_of_klipper() {
        let text = r#"{"id": 4, "error": {"error": "WebRequestError", "message": "Must home"}}"#;

        assert!(matches!(
            Message::read(text.as_bytes()).unwrap(),
            Message::Reply { id: 4, outcome: Err(FirmwareError::Refused { message }) }
                if message == "Must home"
        ));
    }

    #[test]
    fn a_template_comes_back_as_the_update_it_names() {
        let update = Update::RemoteMethod("beep".to_owned());
        let mut message = serde_json::to_value(Template {
            update: update.clone(),
        })
        .unwrap();

        message["params"] = json!({"frequency": 300});

        assert!(matches!(
            Message::read(message.to_string().as_bytes()).unwrap(),
            Message::Update { update: read, params }
                if read == update && params["frequency"] == 300
        ));
    }

    #[test]
    fn what_is_neither_a_reply_nor_an_update_is_passed_over() {
        assert!(matches!(
            Message::read(b"{\"hello\": 1}").unwrap(),
            Message::Unknown
        ));
        assert!(matches!(
            Message::read(b"{\"id\""),
            Err(KlippyError::Malformed(_))
        ));
    }
}
