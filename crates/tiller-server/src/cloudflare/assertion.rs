use std::time::{Duration, SystemTime};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use rsa::signature::Verifier as _;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;

use super::{DoorError, keys::Key};

pub const ALGORITHM: &str = "RS256";

const LONGEST: usize = 16 * 1024;
const LONGEST_NAME: usize = 255;
const TYPE_FOR_AN_APPLICATION: &str = "app";
const OUR_CLOCK_MAY_BE_BEHIND_BY: Duration = Duration::from_mins(1);

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
    crit: Option<Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audiences {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: Audiences,
    exp: u64,
    nbf: Option<u64>,
    iat: Option<u64>,
    #[serde(rename = "type")]
    kind: Option<String>,
    email: Option<String>,
    common_name: Option<String>,
}

pub struct Assertion<'a> {
    signed: &'a str,
    signature: Vec<u8>,
    key_id: String,
    claims: Claims,
}

impl<'a> Assertion<'a> {
    pub fn read(sent: &'a str) -> Result<Self, DoorError> {
        if sent.len() > LONGEST {
            return Err(DoorError::Unreadable);
        }

        let (signed, signature) = sent.rsplit_once('.').ok_or(DoorError::Unreadable)?;
        let (header, claims) = signed.split_once('.').ok_or(DoorError::Unreadable)?;

        let header: Header = decoded(header)?;

        if header.alg != ALGORITHM {
            return Err(DoorError::AnotherAlgorithm);
        }

        if header.crit.is_some() {
            return Err(DoorError::Unreadable);
        }

        Ok(Self {
            signed,
            signature: bytes_of(signature)?,
            key_id: header.kid.ok_or(DoorError::Unreadable)?,
            claims: decoded(claims)?,
        })
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn is_meant_for(&self, issuer: &str, audience: &str) -> Result<(), DoorError> {
        let claims = &self.claims;

        let names_us = match &claims.aud {
            Audiences::One(named) => named == audience,
            Audiences::Many(named) => named.iter().any(|named| named == audience),
        };
        let is_for_an_application = claims
            .kind
            .as_deref()
            .is_none_or(|kind| kind == TYPE_FOR_AN_APPLICATION);

        if claims.iss != issuer {
            Err(DoorError::AnotherTeam)
        } else if !names_us || !is_for_an_application {
            Err(DoorError::AnotherApplication)
        } else {
            Ok(())
        }
    }

    pub fn time_left(&self, now: SystemTime) -> Result<Duration, DoorError> {
        let now = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();

        let begins = Duration::from_secs(self.claims.nbf.or(self.claims.iat).unwrap_or_default());
        let left = Duration::from_secs(self.claims.exp).saturating_sub(now);

        if left.is_zero() {
            Err(DoorError::Expired)
        } else if begins > now + OUR_CLOCK_MAY_BE_BEHIND_BY {
            Err(DoorError::NotYetValid)
        } else {
            Ok(left)
        }
    }

    pub fn is_signed_with(&self, key: &Key) -> Result<(), DoorError> {
        let signature = self
            .signature
            .as_slice()
            .try_into()
            .map_err(|_| DoorError::WrongSignature)?;

        key.verify(self.signed.as_bytes(), &signature)
            .map_err(|_| DoorError::WrongSignature)
    }

    pub fn names(self) -> Result<String, DoorError> {
        [self.claims.email, self.claims.common_name]
            .into_iter()
            .flatten()
            .find(|name| !name.trim().is_empty())
            .filter(|name| name.len() <= LONGEST_NAME && !name.contains(char::is_control))
            .ok_or(DoorError::NamesNobody)
    }
}

fn bytes_of(part: &str) -> Result<Vec<u8>, DoorError> {
    BASE64_URL_SAFE_NO_PAD
        .decode(part)
        .map_err(|_| DoorError::Unreadable)
}

fn decoded<T: DeserializeOwned>(part: &str) -> Result<T, DoorError> {
    serde_json::from_slice(&bytes_of(part)?).map_err(|_| DoorError::Unreadable)
}
