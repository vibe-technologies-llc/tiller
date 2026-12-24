mod apprise_json;
mod discord;
mod matrix;
mod ntfy;
mod telegram;
mod webhook;

use serde::{Deserialize, Serialize};
use tiller_protocol::{
    Secret,
    calls::notices::{NoticeService, Subscription},
};

use self::{
    apprise_json::AppriseJson, discord::Discord, matrix::Matrix, ntfy::Ntfy, telegram::Telegram,
    webhook::Webhook,
};
use super::{DeliveryError, NoticeError, address::Address, courier::Courier, notice::ToDeliver};
use crate::{ApiError, way_out::Origin};

#[derive(Default)]
pub struct Wanted {
    pub address: Option<Secret>,
    pub token: Option<Secret>,
    pub to: Option<String>,
}

impl Wanted {
    fn address(&mut self) -> Option<Secret> {
        self.address.take()
    }

    fn token(&mut self) -> Option<Secret> {
        self.token
            .take()
            .map(|token| Secret::new(token.reveal().trim()))
    }

    fn to(&mut self) -> Option<String> {
        self.to.take().map(|to| to.trim().to_owned())
    }

    fn is_used_up(&self, service: NoticeService) -> Result<(), NoticeError> {
        let left = [
            ("address", self.address.is_some()),
            ("token", self.token.is_some()),
            ("to", self.to.is_some()),
        ];

        match left.into_iter().find(|(_, is_left)| *is_left) {
            Some((field, _)) => Err(NoticeError::NotForThisService { service, field }),
            None => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Service {
    Ntfy(Ntfy),
    Webhook(Webhook),
    Discord(Discord),
    Telegram(Telegram),
    Matrix(Matrix),
    AppriseJson(AppriseJson),
}

impl Service {
    pub fn make(kind: NoticeService, mut wanted: Wanted) -> Result<Self, ApiError> {
        let service = match kind {
            NoticeService::Ntfy => Self::Ntfy(Ntfy::make(&mut wanted)?),
            NoticeService::Webhook => Self::Webhook(Webhook::make(&mut wanted)?),
            NoticeService::Discord => Self::Discord(Discord::make(&mut wanted)?),
            NoticeService::Telegram => Self::Telegram(Telegram::make(&mut wanted)?),
            NoticeService::Matrix => Self::Matrix(Matrix::make(&mut wanted)?),
            NoticeService::AppriseJson => Self::AppriseJson(AppriseJson::make(&mut wanted)?),
        };

        wanted.is_used_up(kind)?;

        Ok(service)
    }

    pub fn ntfy_at(server: &str, topic: &str, token: Option<Secret>) -> Result<Self, NoticeError> {
        Ntfy::at(server, topic, token).map(Self::Ntfy)
    }

    pub fn apprise_json_at(
        address: &str,
        login: Option<(Secret, Secret)>,
    ) -> Result<Self, NoticeError> {
        AppriseJson::at(address, login).map(Self::AppriseJson)
    }

    pub fn changed(&self, mut wanted: Wanted) -> Result<Self, ApiError> {
        let service = match self {
            Self::Ntfy(ntfy) => Self::Ntfy(ntfy.changed(&mut wanted)?),
            Self::Webhook(webhook) => Self::Webhook(webhook.changed(&mut wanted)?),
            Self::Discord(discord) => Self::Discord(discord.changed(&mut wanted)?),
            Self::Telegram(telegram) => Self::Telegram(telegram.changed(&mut wanted)?),
            Self::Matrix(matrix) => Self::Matrix(matrix.changed(&mut wanted)?),
            Self::AppriseJson(json) => Self::AppriseJson(json.changed(&mut wanted)?),
        };

        wanted.is_used_up(self.kind())?;

        Ok(service)
    }

    pub fn kind(&self) -> NoticeService {
        match self {
            Self::Ntfy(_) => NoticeService::Ntfy,
            Self::Webhook(_) => NoticeService::Webhook,
            Self::Discord(_) => NoticeService::Discord,
            Self::Telegram(_) => NoticeService::Telegram,
            Self::Matrix(_) => NoticeService::Matrix,
            Self::AppriseJson(_) => NoticeService::AppriseJson,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Ntfy(_) => "ntfy",
            Self::Webhook(_) => "Webhook",
            Self::Discord(_) => "Discord",
            Self::Telegram(_) => "Telegram",
            Self::Matrix(_) => "Matrix",
            Self::AppriseJson(_) => "JSON",
        }
    }

    pub fn origin(&self) -> Origin {
        match self {
            Self::Ntfy(ntfy) => ntfy.origin().clone(),
            Self::Webhook(webhook) => webhook.origin().clone(),
            Self::Discord(discord) => discord.origin().clone(),
            Self::Telegram(_) => Telegram::origin(),
            Self::Matrix(matrix) => matrix.origin().clone(),
            Self::AppriseJson(json) => json.origin().clone(),
        }
    }

    pub fn as_apprise_would_write_it(&self) -> String {
        let Origin {
            host, is_encrypted, ..
        } = self.origin();

        match self {
            Self::Ntfy(_) => format!("ntfy://{host}"),
            Self::AppriseJson(_) if is_encrypted => format!("jsons://{host}"),
            Self::Webhook(_) | Self::AppriseJson(_) => format!("json://{host}"),
            Self::Discord(_) => "discord://".to_owned(),
            Self::Telegram(_) => "tgram://".to_owned(),
            Self::Matrix(_) => format!("matrix://{host}"),
        }
    }

    pub fn to(&self) -> Option<&str> {
        match self {
            Self::Ntfy(_) | Self::Webhook(_) | Self::Discord(_) | Self::AppriseJson(_) => None,
            Self::Telegram(telegram) => Some(telegram.chat()),
            Self::Matrix(matrix) => Some(matrix.room()),
        }
    }

    pub fn has_token(&self) -> bool {
        match self {
            Self::Ntfy(ntfy) => ntfy.has_token(),
            Self::Webhook(webhook) => webhook.has_token(),
            Self::Discord(_) => false,
            Self::Telegram(_) | Self::Matrix(_) => true,
            Self::AppriseJson(json) => json.has_token(),
        }
    }

    pub fn subscription(&self, display: &str) -> Option<Subscription> {
        match self {
            Self::Ntfy(ntfy) => Some(ntfy.subscription(display)),
            _ => None,
        }
    }

    pub fn does_not_count_twice(&self) -> bool {
        matches!(self, Self::Ntfy(_) | Self::Matrix(_))
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        match self {
            Self::Ntfy(ntfy) => ntfy.deliver(courier, given).await,
            Self::Webhook(webhook) => webhook.deliver(courier, given).await,
            Self::Discord(discord) => discord.deliver(courier, given).await,
            Self::Telegram(telegram) => telegram.deliver(courier, given).await,
            Self::Matrix(matrix) => matrix.deliver(courier, given).await,
            Self::AppriseJson(json) => json.deliver(courier, given).await,
        }
    }
}

fn token_for(
    address: &Address,
    before: (&Address, Option<&Secret>),
    given: Option<Secret>,
) -> Option<Secret> {
    let (address_before, token_before) = before;

    match given {
        Some(token) => Some(token).filter(|token| !token.reveal().is_empty()),
        None if address.origin() == address_before.origin() => token_before.cloned(),
        None => None,
    }
}

fn is_fit_for_a_header(token: &Secret) -> bool {
    !token.reveal().is_empty() && token.reveal().bytes().all(|byte| byte.is_ascii_graphic())
}

fn fit(token: Option<Secret>, service: NoticeService) -> Result<Option<Secret>, NoticeError> {
    match token.filter(|token| !token.reveal().is_empty()) {
        Some(token) if !is_fit_for_a_header(&token) => Err(NoticeError::UnfitToken(service)),
        token => Ok(token),
    }
}
