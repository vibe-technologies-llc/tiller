use hyper::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiller_protocol::{Secret, calls::notices::NoticeService};

use super::{
    super::{
        DeliveryError, NoticeError,
        courier::{Courier, JSON, Letter},
        form::Form,
        notice::ToDeliver,
    },
    Wanted,
};
use crate::way_out::Origin;

const HOST: &str = "api.telegram.org";
const LONGEST_CAPTION: usize = 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Telegram {
    token: Secret,
    chat: String,
}

impl Telegram {
    pub fn make(wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let token = wanted
            .token()
            .ok_or(NoticeError::TokenMissing(NoticeService::Telegram))?;
        let chat = wanted
            .to()
            .ok_or(NoticeError::DestinationMissing(NoticeService::Telegram))?;

        if !is_a_token(token.reveal()) {
            return Err(NoticeError::UnfitToken(NoticeService::Telegram));
        }

        if !is_a_chat(&chat) {
            return Err(NoticeError::UnfitChat);
        }

        Ok(Self { token, chat })
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, NoticeError> {
        Self::make(&mut Wanted {
            token: wanted.token().or_else(|| Some(self.token.clone())),
            to: wanted.to().or_else(|| Some(self.chat.clone())),
            address: None,
        })
    }

    pub fn origin() -> Origin {
        Origin::encrypted(HOST)
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let text = given.as_plain_text();

        let (method, kind, body) = if let Some(picture) = given.picture {
            let caption = text.chars().take(LONGEST_CAPTION).collect::<String>();
            let (kind, body) = Form::new()
                .text("chat_id", &self.chat)
                .text("caption", &caption)
                .picture("photo", picture)
                .whole();

            ("sendPhoto", kind, body)
        } else {
            let message = json!({
                "chat_id": self.chat,
                "text": text,
                "link_preview_options": {"is_disabled": true}
            });

            (
                "sendMessage",
                JSON.to_owned(),
                message.to_string().into_bytes(),
            )
        };

        courier
            .hand_over(Letter {
                to: &Self::origin(),
                method: Method::POST,
                path: format!("/bot{}/{method}", self.token.reveal()),
                token: None,
                headers: Vec::new(),
                kind,
                body,
                reads_reasons: true,
            })
            .await
            .map(|_answer| ())
    }
}

fn is_a_token(token: &str) -> bool {
    token.split_once(':').is_some_and(|(bot, key)| {
        !bot.is_empty()
            && bot.bytes().all(|byte| byte.is_ascii_digit())
            && !key.is_empty()
            && key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn is_a_chat(chat: &str) -> bool {
    match chat.strip_prefix('@') {
        Some(name) => {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        }

        None => chat.parse::<i64>().is_ok(),
    }
}
