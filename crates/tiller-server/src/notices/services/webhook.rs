use base64::{Engine as _, engine::general_purpose::STANDARD};
use hyper::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiller_protocol::{Secret, calls::notices::NoticeService};

use super::{
    super::{
        DeliveryError, NoticeError,
        address::Address,
        courier::{Courier, JSON, Letter},
        notice::ToDeliver,
    },
    Wanted, fit, token_for,
};
use crate::way_out::Origin;

const VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Webhook {
    address: Address,
    token: Option<Secret>,
}

impl Webhook {
    pub fn make(wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let address = wanted
            .address()
            .ok_or(NoticeError::AddressMissing(NoticeService::Webhook))?;

        Ok(Self {
            address: Address::read(address.reveal())?,
            token: fit(wanted.token(), NoticeService::Webhook)?,
        })
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let address = match wanted.address() {
            Some(address) => Address::read(address.reveal())?,
            None => self.address.clone(),
        };
        let token = token_for(
            &address,
            (&self.address, self.token.as_ref()),
            wanted.token(),
        );

        Ok(Self {
            address,
            token: fit(token, NoticeService::Webhook)?,
        })
    }

    pub fn origin(&self) -> &Origin {
        self.address.origin()
    }

    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let notice = given.notice;
        let picture = given.picture.map(
            |picture| json!({"type": picture.kind(), "data": STANDARD.encode(picture.bytes())}),
        );

        let message = json!({
            "version": VERSION,
            "id": notice.id,
            "time": notice.at,
            "event": notice.kind,
            "urgency": notice.urgency,
            "title": notice.title,
            "text": notice.text,
            "file": notice.file,
            "seconds": notice.spent.map(|spent| spent.time.as_secs()),
            "filament_mm": notice.spent.map(|spent| spent.filament),
            "share": notice.share,
            "opens": notice.opens,
            "picture": picture
        });

        courier
            .hand_over(Letter {
                to: self.origin(),
                method: Method::POST,
                path: self.address.path().to_owned(),
                token: self.token.as_ref(),
                headers: Vec::new(),
                kind: JSON.to_owned(),
                body: message.to_string().into_bytes(),
                reads_reasons: false,
            })
            .await
            .map(|_answer| ())
    }
}
