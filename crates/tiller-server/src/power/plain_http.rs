use std::time::Duration;

use hyper::Method;
use serde_json::Value;
use tiller_config::{AskedWith, DeviceUrl, HttpSection};

use super::{
    DeviceTrouble, Switch, Switched,
    over_http::{Heard, Question, Wire, basic},
    until_it_follows,
};
use crate::way_out::Origin;

#[derive(Debug)]
pub struct PlainHttp {
    wire: Wire,
    section: HttpSection,
}

impl PlainHttp {
    pub fn new(wire: Wire, section: HttpSection) -> Self {
        Self { wire, section }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        let heard = self
            .put(Method::GET, &self.section.status)
            .await?
            .agreed()?;

        state_in(&heard.body, self.section.status_key.as_deref()).ok_or(DeviceTrouble::Unreadable)
    }

    pub async fn switch(&self, to: Switch) -> Result<Switched, DeviceTrouble> {
        let method = match self.section.switched_with {
            AskedWith::Get => Method::GET,
            AskedWith::Post => Method::POST,
            AskedWith::Put => Method::PUT,
        };
        let url = match to {
            Switch::On => &self.section.on,
            Switch::Off => &self.section.off,
        };

        self.put(method, url).await?.agreed()?;

        until_it_follows(to, Duration::ZERO, || self.look()).await
    }

    async fn put(&self, method: Method, url: &DeviceUrl) -> Result<Heard, DeviceTrouble> {
        let origin = Origin {
            is_encrypted: url.is_encrypted,
            host: url.host.clone(),
            port: url.port,
        };

        self.wire
            .put(
                &origin,
                Question {
                    method,
                    path: url.path_and_query(),
                    authorization: self.section.login.as_ref().map(basic),
                    json: None,
                },
            )
            .await
    }
}

fn state_in(body: &[u8], key: Option<&str>) -> Option<Switch> {
    let text = str::from_utf8(body).ok()?.trim();

    let Some(key) = key else {
        return Switch::read(text.trim_matches('"'));
    };

    let answer: Value = serde_json::from_str(text).ok()?;
    let found = key.split('.').try_fold(&answer, |value, name| {
        value
            .get(name)
            .or_else(|| value.get(name.parse::<usize>().ok()?))
    })?;

    match found {
        Value::String(word) => Switch::read(word),
        Value::Bool(is_on) => Some(Switch::from_truth(*is_on)),
        Value::Number(number) => Switch::read(&number.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_is_a_word_or_a_field_of_the_answer() {
        for (body, key, state) in [
            ("ON\r\n", None, Some(Switch::On)),
            ("\"off\"", None, Some(Switch::Off)),
            ("0", None, Some(Switch::Off)),
            ("true", None, Some(Switch::On)),
            ("<html>on</html>", None, None),
            ("", None, None),
            (
                r#"{"relay": {"state": "on"}}"#,
                Some("relay.state"),
                Some(Switch::On),
            ),
            (
                r#"{"relays": [{"on": false}]}"#,
                Some("relays.0.on"),
                Some(Switch::Off),
            ),
            (r#"{"state": 1}"#, Some("state"), Some(Switch::On)),
            (r#"{"state": 7}"#, Some("state"), None),
            (r#"{"state": "on"}"#, Some("power"), None),
            ("on", Some("state"), None),
        ] {
            assert_eq!(state_in(body.as_bytes(), key), state, "{body} {key:?}");
        }
    }
}
