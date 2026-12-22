use axum::http::{HeaderMap, header};
use serde_json::{Map, Value};

use crate::ApiError;

const FORM: &str = "application/x-www-form-urlencoded";
const JSON: &str = "application/json";

const CONNECTION_ID: &str = "connection_id";
const NOT_FOR_HANDLERS: [&str; 4] = ["_", "token", "access_token", CONNECTION_ID];

#[derive(Debug, Default)]
pub struct Arguments {
    pub params: Map<String, Value>,
    pub connection_id: Option<u64>,
}

impl Arguments {
    pub fn read(query: &str, headers: &HeaderMap, body: &[u8]) -> Result<Self, ApiError> {
        let mut arguments = Self::default();

        arguments.take_pairs(query.as_bytes());

        if is_kind(headers, FORM) {
            arguments.take_pairs(body);
        } else if is_json(headers) && !body.trim_ascii().is_empty() {
            match serde_json::from_slice(body) {
                Ok(Value::Object(fields)) => arguments.params.extend(fields),
                Ok(Value::Null) => {}
                Ok(_) | Err(_) => return Err(ApiError::UnreadableArguments),
            }
        }

        Ok(arguments)
    }

    fn take_pairs(&mut self, encoded: &[u8]) {
        for (key, value) in form_urlencoded::parse(encoded) {
            let value = value.trim();

            if key == CONNECTION_ID {
                self.connection_id = value.parse().ok();
            }

            if NOT_FOR_HANDLERS.contains(&key.as_ref()) {
                continue;
            }

            let (name, value) = match key.rsplit_once(':') {
                Some((name, hint)) => (name, hinted(value, hint)),
                None => (key.as_ref(), Value::from(value)),
            };

            self.params.insert(name.to_owned(), value);
        }
    }
}

pub fn is_json(headers: &HeaderMap) -> bool {
    is_kind(headers, JSON)
}

fn is_kind(headers: &HeaderMap, kind: &str) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|sent| sent.to_str().ok())
        .and_then(|sent| sent.split(';').next())
        .is_some_and(|sent| sent.trim().eq_ignore_ascii_case(kind))
}

fn hinted(value: &str, hint: &str) -> Value {
    let converted = match hint {
        "int" => value.parse::<i64>().ok().map(Value::from),
        "float" => value.parse::<f64>().ok().and_then(finite),
        "bool" => Some(Value::from(value.eq_ignore_ascii_case("true"))),
        "json" => serde_json::from_str(value).ok(),
        _ => None,
    };

    converted.unwrap_or_else(|| Value::from(value))
}

fn finite(value: f64) -> Option<Value> {
    serde_json::Number::from_f64(value).map(Value::Number)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(query: &str, kind: &str, body: &str) -> Result<Arguments, ApiError> {
        let headers = HeaderMap::from_iter([(header::CONTENT_TYPE, kind.parse().unwrap())]);

        Arguments::read(query, &headers, body.as_bytes())
    }

    fn params(query: &str, kind: &str, body: &str) -> Value {
        Value::Object(read(query, kind, body).unwrap().params)
    }

    #[test]
    fn hints_give_a_query_value_its_type() {
        let query = "seconds:int=120&enabled:bool=true&speed:float=1.5\
            &value:json=%7B%22foo%22%3A21.5%2C%22bar%22%3A%22hello%22%7D&plain=5&odd:int=x";

        assert_eq!(
            params(query, "", ""),
            json!({
                "seconds": 120,
                "enabled": true,
                "speed": 1.5,
                "value": {"foo": 21.5, "bar": "hello"},
                "plain": "5",
                "odd": "x"
            })
        );
    }

    #[test]
    fn the_body_wins_over_the_query() {
        let expected = json!({"a": "query", "b": "body"});

        assert_eq!(
            params("a=query&b=query", "application/json", r#"{"b": "body"}"#),
            expected
        );
        assert_eq!(params("a=query&b=query", FORM, "b=body"), expected);
        assert_eq!(
            params(
                "b=query",
                "application/json; charset=utf-8",
                r#"{"b": [1]}"#
            ),
            json!({"b": [1]})
        );
    }

    #[test]
    fn credentials_and_the_connection_are_kept_from_handlers() {
        let read = read("token=t&access_token=a&_=1&connection_id=12&x=1", "", "").unwrap();

        assert_eq!(read.connection_id, Some(12));
        assert_eq!(Value::Object(read.params), json!({"x": "1"}));
    }

    #[test]
    fn an_empty_json_body_is_no_arguments_and_a_broken_one_is_refused() {
        assert_eq!(params("a=1", "application/json", " "), json!({"a": "1"}));

        for broken in ["{", "[1]", "\"text\""] {
            assert!(matches!(
                read("", "application/json", broken),
                Err(ApiError::UnreadableArguments)
            ));
        }
    }
}
