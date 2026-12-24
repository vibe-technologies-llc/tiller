use base64::{Engine as _, engine::general_purpose::STANDARD};
use hyper::Method;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiller_protocol::{
    Secret,
    calls::notices::{NoticeService, Subscription},
};

use super::{
    super::{
        DeliveryError, NoticeError,
        address::Address,
        courier::{Courier, JSON, Letter},
        notice::{Kind, Notice, ToDeliver, Urgency},
        picture::Picture,
    },
    Wanted, fit, token_for,
};
use crate::{AccessError, ApiError, access::random, way_out::Origin};

const PUBLIC_SERVER: &str = "https://ntfy.sh";
const LONGEST_TOPIC: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ntfy {
    server: Address,
    topic: Secret,
    token: Option<Secret>,
}

impl Ntfy {
    pub fn make(wanted: &mut Wanted) -> Result<Self, ApiError> {
        let server = match wanted.address() {
            Some(address) if !address.reveal().trim().is_empty() => {
                Address::of_a_server(address.reveal())?
            }

            _ => Address::of_a_server(PUBLIC_SERVER)?,
        };

        Ok(Self {
            server,
            topic: new_topic()?,
            token: fit(wanted.token(), NoticeService::Ntfy)?,
        })
    }

    pub fn at(server: &str, topic: &str, token: Option<Secret>) -> Result<Self, NoticeError> {
        if !is_a_topic(topic) {
            return Err(NoticeError::UnfitTopic);
        }

        Ok(Self {
            server: Address::of_a_server(server)?,
            topic: Secret::new(topic),
            token: fit(token, NoticeService::Ntfy)?,
        })
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, ApiError> {
        let server = match wanted.address() {
            Some(address) => Address::of_a_server(address.reveal())?,
            None => self.server.clone(),
        };
        let topic = if server == self.server {
            self.topic.clone()
        } else {
            new_topic()?
        };

        let token = token_for(&server, (&self.server, self.token.as_ref()), wanted.token());

        Ok(Self {
            server,
            topic,
            token: fit(token, NoticeService::Ntfy)?,
        })
    }

    pub fn origin(&self) -> &Origin {
        self.server.origin()
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    pub fn subscription(&self, display: &str) -> Subscription {
        let topic = self.topic.reveal();
        let origin = self.origin();
        let address = format!("{origin}/{topic}");

        let authority = origin
            .to_string()
            .split_once("://")
            .map_or_default(|(_, authority)| authority.to_owned());
        let display = utf8_percent_encode(display, NON_ALPHANUMERIC);
        let unencrypted = if origin.is_encrypted {
            ""
        } else {
            "&secure=false"
        };

        let mut warnings = vec![
            "Whoever knows this address reads the notices. Show it to nobody else.".to_owned(),
            format!(
                "{} carries the notices and can read them, file names and pictures included.",
                origin.host
            ),
        ];

        if !origin.is_encrypted {
            warnings.push(
                "They cross your home network unencrypted, and away from home the phone cannot \
                 fetch them from there."
                    .to_owned(),
            );
        }

        Subscription {
            server: origin.to_string(),
            topic: self.topic.clone(),
            qr_code_for_android: Secret::new(format!(
                "ntfy://{authority}/{topic}?display={display}{unencrypted}"
            )),
            qr_code_for_iphone: Secret::new(address.clone()),
            address: Secret::new(address),
            warnings,
        }
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let letter = match given.picture {
            Some(picture) => self.with_a_picture(given.notice, picture),
            None => self.in_words(given.notice),
        };

        courier.hand_over(letter).await.map(|_answer| ())
    }

    fn in_words(&self, notice: &Notice) -> Letter<'_> {
        let mut message = json!({
            "topic": self.topic.reveal(),
            "title": notice.title,
            "message": notice.text,
            "priority": priority_of(notice.urgency),
            "tags": [tag_of(notice.kind)],
            "sequence_id": notice.id
        });

        if let Some(opens) = &notice.opens {
            message["click"] = json!(opens);
        }

        Letter {
            method: Method::POST,
            path: "/".to_owned(),
            headers: Vec::new(),
            kind: JSON.to_owned(),
            body: message.to_string().into_bytes(),
            ..self.letter()
        }
    }

    fn with_a_picture(&self, notice: &Notice, picture: &Picture) -> Letter<'_> {
        let mut headers = vec![
            ("x-title", encoded(&notice.title)),
            ("x-message", encoded(&notice.text)),
            ("x-priority", priority_of(notice.urgency).to_string()),
            ("x-tags", tag_of(notice.kind).to_owned()),
            ("x-filename", picture.name().to_owned()),
            ("x-sequence-id", notice.id.clone()),
        ];

        if let Some(opens) = &notice.opens {
            headers.push(("x-click", encoded(opens)));
        }

        Letter {
            method: Method::PUT,
            path: format!("/{}", self.topic.reveal()),
            headers,
            kind: picture.kind().to_owned(),
            body: picture.bytes().to_vec(),
            ..self.letter()
        }
    }

    fn letter(&self) -> Letter<'_> {
        Letter {
            to: self.origin(),
            method: Method::POST,
            path: String::new(),
            token: self.token.as_ref(),
            headers: Vec::new(),
            kind: String::new(),
            body: Vec::new(),
            reads_reasons: true,
        }
    }
}

fn is_a_topic(topic: &str) -> bool {
    (1..=LONGEST_TOPIC).contains(&topic.len())
        && topic
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn new_topic() -> Result<Secret, ApiError> {
    let name = random::unguessable_name().map_err(AccessError::from)?;

    Ok(Secret::new(name))
}

fn encoded(text: &str) -> String {
    format!("=?UTF-8?B?{}?=", STANDARD.encode(text))
}

fn priority_of(urgency: Urgency) -> u8 {
    match urgency {
        Urgency::Normal => 3,
        Urgency::High => 4,
        Urgency::Urgent => 5,
    }
}

fn tag_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Finished => "white_check_mark",
        Kind::Failed | Kind::Shutdown => "rotating_light",
        Kind::Cancelled => "x",
        Kind::Paused => "pause_button",
        Kind::FirstLayer => "seedling",
        Kind::Share => "hourglass_flowing_sand",
        Kind::QueueWaits => "inbox_tray",
        Kind::Macro => "speech_balloon",
        Kind::Test => "wave",
    }
}
