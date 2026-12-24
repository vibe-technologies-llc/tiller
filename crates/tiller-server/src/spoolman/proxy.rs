use std::collections::BTreeMap;

use hyper::{HeaderMap, Method, header::SET_COOKIE};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};
use serde_json::{Value, json};
use tiller_protocol::calls::spoolman::{AskSpoolman, SpoolmanAnswer, SpoolmanRefusal};

use super::{Spoolman, SpoolmanError, server::Heard};

const VERSION: &str = "/v1/";
const LONGEST_PATH: usize = 8 * 1024;
const UNFIT_IN_A_QUERY: &AsciiSet = &CONTROLS.add(b' ').add(b'"').add(b'#').add(b'<').add(b'>');

struct Request {
    method: Method,
    path: String,
    body: Option<Value>,
}

impl Request {
    fn read(asked: AskSpoolman, largest_body: usize) -> Result<Self, SpoolmanError> {
        let method = match asked.request_method.as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            "PUT" => Method::PUT,
            "PATCH" => Method::PATCH,
            "DELETE" => Method::DELETE,
            _ => return Err(SpoolmanError::InvalidMethod(asked.request_method)),
        };

        if asked.body.is_some() && method == Method::GET {
            return Err(SpoolmanError::BodyOfAGet);
        }

        if asked
            .body
            .as_ref()
            .is_some_and(|body| body.to_string().len() > largest_body)
        {
            return Err(SpoolmanError::BodyTooLarge(largest_body));
        }

        Ok(Self {
            method,
            path: path_of(&asked.path, asked.query.as_deref())?,
            body: asked.body,
        })
    }
}

fn path_of(path: &str, query: Option<&str>) -> Result<String, SpoolmanError> {
    if !path.starts_with(VERSION) {
        return Err(SpoolmanError::InvalidPath);
    }

    if !path.split('/').all(stays_below) {
        return Err(SpoolmanError::PathLeadsElsewhere);
    }

    let whole = match query {
        Some(query) => format!("{path}?{}", utf8_percent_encode(query, UNFIT_IN_A_QUERY)),
        None => path.to_owned(),
    };

    if whole.len() > LONGEST_PATH {
        return Err(SpoolmanError::PathTooLong(LONGEST_PATH));
    }

    Ok(whole)
}

fn stays_below(part: &str) -> bool {
    let is_plain = |sign: u8| sign.is_ascii_graphic() && !b"?#\"<>\\^`{|}".contains(&sign);

    if !part.bytes().all(is_plain) {
        return false;
    }

    let decoded = percent_decode_str(part).collect::<Vec<_>>();

    decoded != b"."
        && decoded != b".."
        && !decoded
            .iter()
            .any(|sign| b"/\\%".contains(sign) || sign.is_ascii_control())
}

impl Spoolman {
    pub async fn pass_on(&self, asked: AskSpoolman) -> Result<Value, SpoolmanError> {
        let is_told_apart = asked.use_v2_response;
        let request = Request::read(asked, self.largest_request)?;

        match self.put(request).await {
            Ok(heard) if is_told_apart => Ok(json!(SpoolmanAnswer {
                response: heard.json,
                response_headers: Some(as_written_by_tornado(&heard.headers)),
                error: None,
            })),

            Ok(heard) => Ok(heard.json),

            Err(error) if is_told_apart => Ok(json!(SpoolmanAnswer {
                response: Value::Null,
                response_headers: None,
                error: Some(refusal_in(&error)),
            })),

            Err(error) => Err(error),
        }
    }

    async fn put(&self, request: Request) -> Result<Heard, SpoolmanError> {
        let Request { method, path, body } = request;

        if !self.is_connected() {
            return Err(SpoolmanError::NotAvailable);
        }

        let _turn = self
            .turns
            .acquire()
            .await
            .map_err(|_| SpoolmanError::NotAvailable)?;

        self.server
            .ask(method, &path, body.as_ref())
            .await
            .map_err(SpoolmanError::Trouble)
    }
}

fn refusal_in(error: &SpoolmanError) -> SpoolmanRefusal {
    let status = match error {
        SpoolmanError::Trouble(super::SpoolmanTrouble::Refused { status, .. }) => *status,
        other => other.status(),
    };

    SpoolmanRefusal {
        status_code: status.as_u16(),
        message: error.to_string(),
    }
}

fn as_written_by_tornado(headers: &HeaderMap) -> BTreeMap<String, String> {
    headers
        .iter()
        .filter(|(name, _)| *name != SET_COOKIE)
        .map(|(name, value)| {
            let name = name
                .as_str()
                .split('-')
                .map(with_a_capital)
                .collect::<Vec<_>>()
                .join("-");

            (name, String::from_utf8_lossy(value.as_bytes()).into_owned())
        })
        .collect()
}

fn with_a_capital(word: &str) -> String {
    let (first, rest) = word.split_at(word.len().min(1));

    format!("{}{rest}", first.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(method: &str, path: &str, body: Option<Value>) -> AskSpoolman {
        AskSpoolman {
            use_v2_response: true,
            request_method: method.to_owned(),
            path: path.to_owned(),
            query: None,
            body,
        }
    }

    #[test]
    fn only_what_lies_below_the_api_is_asked_for() {
        for path in [
            "/v1/spool",
            "/v1/spool/3",
            "/v1/setting/currency",
            "/v1/field/spool/a%20b",
        ] {
            assert_eq!(path_of(path, None).unwrap(), path);
        }

        for path in ["", "v1/spool", "/v1", "/v2/spool", "/api/v1/spool", "//v1/"] {
            assert!(
                matches!(path_of(path, None), Err(SpoolmanError::InvalidPath)),
                "{path}"
            );
        }

        for path in [
            "/v1/../../admin",
            "/v1/./spool",
            "/v1/%2e%2e/%2E%2e/admin",
            "/v1/%252e%252e/admin",
            "/v1/a%2f..%2fb",
            "/v1/..\\admin",
            "/v1/spool?a=1",
            "/v1/spool#a",
            "/v1/spool HTTP/1.1\r\nhost: elsewhere",
            "/v1/@elsewhere/\u{e9}",
        ] {
            assert!(
                matches!(path_of(path, None), Err(SpoolmanError::PathLeadsElsewhere)),
                "{path}"
            );
        }
    }

    #[test]
    fn a_query_stays_a_query_whatever_is_in_it() {
        assert_eq!(
            path_of("/v1/spool", Some("allow_archived=false&a=1/2?")).unwrap(),
            "/v1/spool?allow_archived=false&a=1/2?"
        );
        assert_eq!(
            path_of("/v1/spool", Some("name=PLA \u{fc}\r\n#x")).unwrap(),
            "/v1/spool?name=PLA%20%C3%BC%0D%0A%23x"
        );
        assert!(matches!(
            path_of("/v1/spool", Some(&"a".repeat(LONGEST_PATH))),
            Err(SpoolmanError::PathTooLong(_))
        ));
    }

    #[test]
    fn methods_and_bodies_are_bounded() {
        let refused = |asked| Request::read(asked, 64).err().unwrap().to_string();

        assert_eq!(
            refused(asked("CONNECT", "/v1/spool", None)),
            "Invalid HTTP method: CONNECT"
        );
        assert_eq!(
            refused(asked("GET", "/v1/spool", Some(json!({})))),
            "GET requests cannot have a body"
        );
        assert_eq!(
            refused(asked("POST", "/v1/spool", Some(json!("a".repeat(64))))),
            "a request to Spoolman has 64 bytes at most"
        );
    }

    #[test]
    fn a_header_is_named_as_moonraker_names_it() {
        assert_eq!(
            ["content-type", "x-total-count", "etag"].map(|name| {
                let headers = HeaderMap::from_iter([(name.parse().unwrap(), "1".parse().unwrap())]);

                as_written_by_tornado(&headers).pop_first().unwrap().0
            }),
            ["Content-Type", "X-Total-Count", "Etag"]
        );
    }
}
