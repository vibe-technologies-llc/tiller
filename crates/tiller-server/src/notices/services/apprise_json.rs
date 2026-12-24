use base64::{Engine as _, engine::general_purpose::STANDARD};
use hyper::{Method, header};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tiller_protocol::{Secret, calls::notices::NoticeService};

use super::{
    super::{
        DeliveryError, NoticeError,
        address::Address,
        courier::{Courier, JSON, Letter},
        notice::{Kind, ToDeliver},
    },
    Wanted, fit,
};
use crate::way_out::Origin;

const VERSION: &str = "1.0";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AppriseJson {
    address: Address,
    credential: Option<Credential>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Credential {
    Token(Secret),
    Login { user: Secret, password: Secret },
}

impl AppriseJson {
    pub fn make(wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let address = wanted
            .address()
            .ok_or(NoticeError::AddressMissing(NoticeService::AppriseJson))?;

        Ok(Self {
            address: Address::read(address.reveal())?,
            credential: credential_of(wanted.token())?,
        })
    }

    pub fn at(address: &str, login: Option<(Secret, Secret)>) -> Result<Self, NoticeError> {
        Ok(Self {
            address: Address::read(address)?,
            credential: login.map(|(user, password)| Credential::Login { user, password }),
        })
    }

    pub fn changed(&self, wanted: &mut Wanted) -> Result<Self, NoticeError> {
        let address = match wanted.address() {
            Some(address) => Address::read(address.reveal())?,
            None => self.address.clone(),
        };

        let credential = match wanted.token() {
            Some(token) => credential_of(Some(token))?,

            None => self
                .credential
                .clone()
                .filter(|_| address.origin() == self.address.origin()),
        };

        Ok(Self {
            address,
            credential,
        })
    }

    pub fn origin(&self) -> &Origin {
        self.address.origin()
    }

    pub fn has_token(&self) -> bool {
        self.credential.is_some()
    }

    pub async fn deliver(
        &self,
        courier: &Courier<'_>,
        given: &ToDeliver<'_>,
    ) -> Result<(), DeliveryError> {
        let attachments = given
            .picture
            .map(|picture| {
                json!({
                    "filename": picture.name(),
                    "base64": STANDARD.encode(picture.bytes()),
                    "mimetype": picture.kind()
                })
            })
            .into_iter()
            .collect::<Vec<_>>();

        let message = json!({
            "version": VERSION,
            "title": given.notice.title,
            "message": given.notice.text,
            "attachments": attachments,
            "type": type_of(given.notice.kind)
        });

        let (token, login) = match &self.credential {
            Some(Credential::Token(token)) => (Some(token), None),
            Some(Credential::Login { user, password }) => (None, Some(basic(user, password))),
            None => (None, None),
        };

        courier
            .hand_over(Letter {
                to: self.origin(),
                method: Method::POST,
                path: self.address.path().to_owned(),
                token,
                headers: login
                    .map(|login| (header::AUTHORIZATION.as_str(), login))
                    .into_iter()
                    .collect(),
                kind: JSON.to_owned(),
                body: message.to_string().into_bytes(),
                reads_reasons: false,
            })
            .await
            .map(|_answer| ())
    }
}

fn credential_of(token: Option<Secret>) -> Result<Option<Credential>, NoticeError> {
    Ok(fit(token, NoticeService::AppriseJson)?.map(Credential::Token))
}

fn basic(user: &Secret, password: &Secret) -> String {
    let login = format!("{}:{}", user.reveal(), password.reveal());

    format!("Basic {}", STANDARD.encode(login))
}

fn type_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Finished => "success",
        Kind::Failed | Kind::Shutdown => "failure",
        Kind::Cancelled | Kind::Paused | Kind::QueueWaits => "warning",
        Kind::FirstLayer | Kind::Share | Kind::Macro | Kind::Test => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(address: Option<&str>, token: Option<&str>) -> Wanted {
        Wanted {
            address: address.map(Secret::new),
            token: token.map(Secret::new),
            to: None,
        }
    }

    #[test]
    fn a_login_stays_with_the_address_it_was_given_for() {
        let login = (Secret::new("ada"), Secret::new("hunter2"));
        let brought = AppriseJson::at("https://a.example/x", Some(login)).unwrap();

        let has_a_login_after = |address, token| {
            let changed = brought.changed(&mut wanted(address, token)).unwrap();

            matches!(changed.credential, Some(Credential::Login { .. }))
        };

        assert!(has_a_login_after(None, None));
        assert!(has_a_login_after(Some("https://a.example/y"), None));
        assert!(!has_a_login_after(Some("https://b.example/x"), None));
        assert!(!has_a_login_after(None, Some("tk_1")));
        assert!(!has_a_login_after(None, Some("")));

        let printed = format!("{brought:?}");

        assert!(!printed.contains("hunter2") && !printed.contains("ada"));
    }
}
