use serde_json::{Map, Value, json};

use crate::{connection::Fields, refusal::Refusal};

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: Value,
    pub method: String,
    params: Fields,
}

impl Request {
    pub fn read(message: &[u8]) -> Option<Self> {
        let Ok(Value::Object(mut request)) = serde_json::from_slice(message) else {
            return None;
        };
        let id = request.remove("id").unwrap_or_default();
        let Some(Value::String(method)) = request.remove("method") else {
            return None;
        };

        match request.remove("params") {
            None => Some(Self {
                id,
                method,
                params: Map::new(),
            }),

            Some(Value::Object(params)) => Some(Self { id, method, params }),
            Some(_) => None,
        }
    }

    pub fn text(&self, name: &'static str) -> Result<&str, Refusal> {
        self.params
            .get(name)
            .ok_or(Refusal::MissingArgument { name })?
            .as_str()
            .ok_or(Refusal::WrongArgumentType { name })
    }

    pub fn dictionary(&self, name: &'static str) -> Result<&Fields, Refusal> {
        self.optional_dictionary(name)?
            .ok_or(Refusal::MissingArgument { name })
    }

    pub fn optional_dictionary(&self, name: &'static str) -> Result<Option<&Fields>, Refusal> {
        self.params
            .get(name)
            .map(|value| value.as_object().ok_or(Refusal::WrongArgumentType { name }))
            .transpose()
    }
}

pub fn answer(id: Value, outcome: Result<Value, Refusal>) -> Option<Value> {
    if id.is_null() {
        return None;
    }

    let (field, content) = match outcome {
        Ok(result) => ("result", result),

        Err(refusal) => (
            "error",
            json!({"error": "WebRequestError", "message": refusal.to_string()}),
        ),
    };

    Some(Value::Object(Map::from_iter([
        ("id".to_owned(), id),
        (field.to_owned(), content),
    ])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_a_request_is_dropped() {
        for message in [
            "",
            "not json",
            "[]",
            r#"{"id": 1}"#,
            r#"{"id": 1, "method": 5}"#,
            r#"{"id": 1, "method": "info", "params": []}"#,
        ] {
            assert_eq!(Request::read(message.as_bytes()), None, "{message}");
        }
    }

    #[test]
    fn a_request_without_an_id_gets_no_answer() {
        assert_eq!(answer(Value::Null, Ok(json!({}))), None);
    }
}
