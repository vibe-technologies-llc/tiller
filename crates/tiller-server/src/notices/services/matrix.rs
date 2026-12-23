use hyper::Method;
use percent_encoding::utf8_percent_encode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tiller_protocol::{Secret, calls::notices::NoticeService};

use super::{
    super::{
        DeliveryError, NoticeError,
        address::Address,
        courier::{Courier, JSON, Letter},
        notice::ToDeliver,
        picture::Picture,
    },
    Wanted, fit, token_for,
};
use crate::{files::NOT_IN_A_PATH, way_out::Origin};

const LONGEST_ROOM: usize = 255;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Matrix {
    server: Address,
    token: Secret,
    room: String,
}

impl Matrix {
    pub fn make(wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let server = wanted
            .address()
            .ok_or(NoticeError::AddressMissing(NoticeService::Matrix))?;

        Self::of(
            Address::of_a_server(server.reveal())?,
            wanted.token(),
            wanted
                .to()
                .ok_or(NoticeError::DestinationMissing(NoticeService::Matrix))?,
        )
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let server = match wanted.address() {
            Some(address) => Address::of_a_server(address.reveal())?,
            None => self.server.clone(),
        };
        let token = token_for(&server, (&self.server, Some(&self.token)), wanted.token());

        Self::of(
            server,
            token,
            wanted.to().unwrap_or_else(|| self.room.clone()),
        )
    }

    fn of(server: Address, token: Option<Secret>, room: String) -> Result<Self, NoticeError> {
        let token = fit(token, NoticeService::Matrix)?
            .ok_or(NoticeError::TokenMissing(NoticeService::Matrix))?;

        let is_a_room = room.len() > 1
            && room.len() <= LONGEST_ROOM
            && room.starts_with('!')
            && !room.contains(|character: char| character.is_control() || character == ' ');

        if is_a_room {
            Ok(Self {
                server,
                token,
                room,
            })
        } else {
            Err(NoticeError::UnfitRoom)
        }
    }

    pub fn origin(&self) -> &Origin {
        self.server.origin()
    }

    pub fn room(&self) -> &str {
        &self.room
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let words = json!({"msgtype": "m.text", "body": given.as_plain_text()});

        self.say(courier, &given.notice.id, &words).await?;

        if let Some(picture) = given.picture
            && let Err(error) = self.show(courier, &given.notice.id, picture).await
        {
            tracing::warn!(
                error = error.in_full(),
                "a notice went out without its picture"
            );
        }

        Ok(())
    }

    async fn show(
        &self,
        courier: &Courier<'_>,
        id: &str,
        picture: &Picture,
    ) -> Result<(), DeliveryError> {
        let answer = courier
            .hand_over(Letter {
                method: Method::POST,
                path: format!("/_matrix/media/v3/upload?filename={}", picture.name()),
                kind: picture.kind().to_owned(),
                body: picture.bytes().to_vec(),
                ..self.letter()
            })
            .await?;

        let place = serde_json::from_slice::<Value>(&answer)
            .ok()
            .and_then(|answer| Some(answer.get("content_uri")?.as_str()?.to_owned()))
            .ok_or_else(|| DeliveryError::PictureLost {
                host: self.origin().host.clone(),
            })?;

        let shown = json!({
            "msgtype": "m.image",
            "body": picture.name(),
            "url": place,
            "info": {"mimetype": picture.kind(), "size": picture.bytes().len()}
        });

        self.say(courier, &format!("{id}-picture"), &shown).await
    }

    async fn say(
        &self,
        courier: &Courier<'_>,
        transaction: &str,
        content: &Value,
    ) -> Result<(), DeliveryError> {
        let room = utf8_percent_encode(&self.room, NOT_IN_A_PATH);

        courier
            .hand_over(Letter {
                method: Method::PUT,
                path: format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/{transaction}"),
                kind: JSON.to_owned(),
                body: content.to_string().into_bytes(),
                ..self.letter()
            })
            .await
            .map(|_answer| ())
    }

    fn letter(&self) -> Letter<'_> {
        Letter {
            to: self.origin(),
            method: Method::PUT,
            path: String::new(),
            token: Some(&self.token),
            headers: Vec::new(),
            kind: String::new(),
            body: Vec::new(),
            reads_reasons: true,
        }
    }
}
