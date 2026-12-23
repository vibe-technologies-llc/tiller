use hyper::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiller_protocol::calls::notices::NoticeService;

use super::{
    super::{
        DeliveryError, NoticeError,
        address::Address,
        courier::{Courier, JSON, Letter},
        form::Form,
        notice::{ToDeliver, Urgency},
    },
    Wanted,
};
use crate::way_out::Origin;

const HOSTS: [&str; 4] = [
    "discord.com",
    "discordapp.com",
    "canary.discord.com",
    "ptb.discord.com",
];
const PATH: &str = "/api/webhooks/";

const GREEN: u32 = 0x002e_a043;
const AMBER: u32 = 0x00d2_9922;
const RED: u32 = 0x00da_3633;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Discord {
    address: Address,
}

impl Discord {
    pub fn make(wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let address = wanted
            .address()
            .ok_or(NoticeError::AddressMissing(NoticeService::Discord))?;
        let address = Address::read(address.reveal())?;
        let origin = address.origin();

        let is_discords = HOSTS.iter().any(|host| *origin == Origin::encrypted(host));

        if is_discords && address.path().starts_with(PATH) {
            Ok(Self { address })
        } else {
            Err(NoticeError::NotADiscordWebhook)
        }
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, NoticeError> {
        if wanted.address.is_some() {
            Self::make(wanted)
        } else {
            Ok(self.clone())
        }
    }

    pub fn origin(&self) -> &Origin {
        self.address.origin()
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let notice = given.notice;

        let mut embed = json!({
            "title": notice.title,
            "description": notice.text,
            "color": match notice.urgency {
                Urgency::Normal => GREEN,
                Urgency::High => AMBER,
                Urgency::Urgent => RED,
            }
        });

        if let Some(opens) = &notice.opens {
            embed["url"] = json!(opens);
        }

        if let Some(picture) = given.picture {
            embed["image"] = json!({"url": format!("attachment://{}", picture.name())});
        }

        let message = json!({"embeds": [embed], "allowed_mentions": {"parse": []}}).to_string();
        let (kind, body) = match given.picture {
            Some(picture) => Form::new()
                .text("payload_json", &message)
                .picture("files[0]", picture)
                .whole(),
            None => (JSON.to_owned(), message.into_bytes()),
        };

        let path = self.address.path();
        let joint = if path.contains('?') { '&' } else { '?' };

        courier
            .hand_over(Letter {
                to: self.origin(),
                method: Method::POST,
                path: format!("{path}{joint}wait=true"),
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
