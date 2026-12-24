use std::time::Duration;

use futures_util::TryFutureExt as _;
use hyper::{
    HeaderMap, Method, Request, StatusCode,
    header::{ACCEPT, CONTENT_TYPE, HeaderValue, USER_AGENT},
};
use serde_json::{Value, json};
use tiller_config::SpoolmanUrl;
use tokio::time::timeout;
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{client::IntoClientRequest as _, protocol::WebSocketConfig},
};

use super::SpoolmanTrouble;
use crate::{
    Limits, WayOut,
    way_out::{OUR_NAME, Origin, Wire},
};

const JSON: &str = "application/json";
const LARGEST_EVENT: usize = 1024 * 1024;

pub type LiveConnection = WebSocketStream<Box<dyn Wire>>;

#[derive(Debug)]
pub struct SpoolmanServer {
    way_out: WayOut,
    origin: Origin,
    api: String,
    within: Duration,
    largest_answer: usize,
}

#[derive(Debug)]
pub struct Heard {
    pub headers: HeaderMap,
    pub json: Value,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spool {
    Has { used: f64 },
    IsGone,
}

impl SpoolmanServer {
    pub fn new(url: &SpoolmanUrl, way_out: WayOut, limits: &Limits) -> Self {
        Self {
            way_out,
            origin: Origin {
                is_encrypted: url.is_encrypted(),
                host: url.host().to_owned(),
                port: url.port(),
            },
            api: format!("{}/api", url.base()),
            within: limits.spoolman_answer,
            largest_answer: limits.spoolman_answer_bytes,
        }
    }

    pub async fn ask(
        &self,
        method: Method,
        path: &str,
        json: Option<&Value>,
    ) -> Result<Heard, SpoolmanTrouble> {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.api))
            .header(ACCEPT, JSON);

        if json.is_some() {
            request = request.header(CONTENT_TYPE, JSON);
        }

        let answered = self
            .way_out
            .send(
                &self.origin,
                request,
                json.map_or_else(Vec::new, |json| json.to_string().into_bytes()),
                self.largest_answer,
                self.within,
            )
            .await?;
        let status = answered.status;

        if status.is_redirection() {
            return Err(SpoolmanTrouble::LeadsElsewhere(status));
        }

        let body = answered.body;

        if !status.is_success() {
            return Err(SpoolmanTrouble::Refused {
                status,
                message: body.ok().as_deref().and_then(message_in),
            });
        }

        let body = body?;
        let json = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).map_err(|_| SpoolmanTrouble::Unreadable)?
        };

        Ok(Heard {
            headers: answered.headers,
            json,
        })
    }

    pub async fn look_at(&self, spool: i64) -> Result<Spool, SpoolmanTrouble> {
        let path = format!("/v1/spool/{spool}");

        spool_in(self.ask(Method::GET, &path, None).await)
    }

    pub async fn use_length(&self, spool: i64, length: f64) -> Result<Spool, SpoolmanTrouble> {
        let path = format!("/v1/spool/{spool}/use");
        let used = json!({"use_length": length});

        spool_in(self.ask(Method::PUT, &path, Some(&used)).await)
    }

    pub async fn listen(&self) -> Result<LiveConnection, SpoolmanTrouble> {
        let seconds = self.within.as_secs();
        let refused = |error| SpoolmanTrouble::NoLiveConnection(Box::new(error));
        let scheme = if self.origin.is_encrypted {
            "wss"
        } else {
            "ws"
        };

        let mut request = format!(
            "{scheme}://{}{}/v1/spool",
            self.origin.authority(),
            self.api
        )
        .into_client_request()
        .map_err(refused)?;

        request
            .headers_mut()
            .insert(USER_AGENT, HeaderValue::from_static(OUR_NAME));

        let bounds = WebSocketConfig::default()
            .max_message_size(Some(LARGEST_EVENT))
            .max_frame_size(Some(LARGEST_EVENT));

        let connected = async {
            let wire = self.way_out.connect(&self.origin).await?;

            client_async_with_config(request, wire, Some(bounds))
                .map_err(refused)
                .await
        };
        let (connection, _) = timeout(self.within, connected)
            .await
            .map_err(|_| SpoolmanTrouble::LiveConnectionTookTooLong { seconds })??;

        Ok(connection)
    }
}

fn message_in(body: &[u8]) -> Option<String> {
    let said: Value = serde_json::from_slice(body).ok()?;

    Some(said["message"].as_str()?.to_owned())
}

fn spool_in(answered: Result<Heard, SpoolmanTrouble>) -> Result<Spool, SpoolmanTrouble> {
    match answered {
        Ok(Heard { json, .. }) => json["used_length"]
            .as_f64()
            .map(|used| Spool::Has { used })
            .ok_or(SpoolmanTrouble::Unreadable),

        Err(SpoolmanTrouble::Refused {
            status: StatusCode::NOT_FOUND,
            message: Some(_),
        }) => Ok(Spool::IsGone),

        Err(trouble) => Err(trouble),
    }
}
