use std::time::Duration;

use hyper::{Method, Request, header};
use serde_json::Value;
use tiller_protocol::Secret;

use super::DeliveryError;
use crate::{
    WayOut,
    way_out::{Answered, Origin},
};

pub const JSON: &str = "application/json";

const LARGEST_ANSWER: usize = 64 * 1024;
const LONGEST_REASON: usize = 200;
const LONGEST_WORD_NOBODY_HIDES: usize = 15;
const WHERE_A_REASON_STANDS: [&str; 3] = ["description", "error", "message"];

pub struct Letter<'a> {
    pub to: &'a Origin,
    pub method: Method,
    pub path: String,
    pub token: Option<&'a Secret>,
    pub headers: Vec<(&'static str, String)>,
    pub kind: String,
    pub body: Vec<u8>,
    pub reads_reasons: bool,
}

pub struct Courier<'a> {
    pub way_out: &'a WayOut,
    pub within: Duration,
}

impl Courier<'_> {
    pub async fn hand_over(&self, letter: Letter<'_>) -> Result<Vec<u8>, DeliveryError> {
        let host = letter.to.host.clone();
        let hidden = [
            letter
                .token
                .map_or_default(|token| token.reveal().to_owned()),
            letter.path.clone(),
        ];

        let mut request = Request::builder()
            .method(letter.method)
            .uri(letter.path)
            .header(header::CONTENT_TYPE, letter.kind)
            .header(header::CONTENT_LENGTH, letter.body.len());

        if let Some(token) = letter.token {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", token.reveal()));
        }

        for (name, value) in letter.headers {
            request = request.header(name, value);
        }

        let answered = self
            .way_out
            .send(letter.to, request, letter.body, LARGEST_ANSWER, self.within)
            .await;

        let Answered { status, body, .. } = match answered {
            Ok(answered) => answered,
            Err(source) => return Err(DeliveryError::NotHandedOver { host, source }),
        };

        if status.is_success() {
            return Ok(body.unwrap_or_default());
        }

        if status.is_redirection() {
            return Err(DeliveryError::SentElsewhere { host, status });
        }

        let said = letter
            .reads_reasons
            .then(|| reason_in(&body.unwrap_or_default(), &hidden))
            .flatten();

        Err(DeliveryError::Refused { host, status, said })
    }
}

fn reason_in(body: &[u8], hidden: &[String]) -> Option<String> {
    let answer = serde_json::from_slice::<Value>(body).ok()?;

    let reason = WHERE_A_REASON_STANDS
        .iter()
        .find_map(|key| answer.get(key)?.as_str())?;
    let gives_something_away = hidden
        .iter()
        .flat_map(|hidden| hidden.split(['/', ':', '?', '&', '=']))
        .filter(|part| part.len() > LONGEST_WORD_NOBODY_HIDES)
        .any(|part| reason.contains(part));

    let words = reason
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(LONGEST_REASON)
        .collect::<String>();

    (!gives_something_away && !words.trim().is_empty()).then(|| words.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_repeated_unless_it_holds_what_nobody_should_see() {
        let hidden = ["tk_AgQdq7mVBoFD37zQVN29".to_owned(), "/a/b".to_owned()];
        let reason = |body: &str| reason_in(body.as_bytes(), &hidden);

        assert_eq!(
            reason(r#"{"code": 40301, "error": "forbidden\n"}"#),
            Some("forbidden".to_owned())
        );
        assert_eq!(
            reason(r#"{"description": "Bad Request: chat not found"}"#),
            Some("Bad Request: chat not found".to_owned())
        );
        assert_eq!(
            reason(r#"{"error": "no tk_AgQdq7mVBoFD37zQVN29 here"}"#),
            None
        );
        assert_eq!(reason("<html>"), None);
        assert_eq!(reason(r#"{"error": 5}"#), None);
        assert_eq!(
            reason(&format!(r#"{{"error": "{}"}}"#, "x".repeat(1000))).map(|said| said.len()),
            Some(LONGEST_REASON)
        );
    }
}
