use std::time::{Duration, SystemTime};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, Signer as _, SigningKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use tiller_protocol::Secret;
use tiller_store::SigningKey as StoredKey;

use super::{AccessError, random};

const ALGORITHM: &str = "EdDSA";
const TYPE: &str = "JWT";
const ISSUER: &str = "tiller";
const AUDIENCE: &str = "Moonraker";

const LONGEST_TOKEN: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenKind {
    Access,
    Refresh,
}

impl TokenKind {
    const fn lifetime(self) -> Duration {
        match self {
            Self::Access => Duration::from_hours(1),
            Self::Refresh => Duration::from_hours(90 * 24),
        }
    }
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    typ: String,
    kid: String,
}

#[derive(Deserialize, Serialize)]
struct Claims {
    iss: String,
    aud: String,
    iat: u64,
    exp: u64,
    username: String,
    token_type: TokenKind,
}

#[derive(Clone)]
pub struct Signer {
    id: String,
    key: SigningKey,
}

impl Signer {
    pub fn make() -> Result<StoredKey, AccessError> {
        Ok(StoredKey {
            id: BASE64_URL_SAFE_NO_PAD.encode(random::bytes::<32>()?),
            seed: random::bytes()?,
        })
    }

    pub fn from_stored(stored: &StoredKey) -> Self {
        Self {
            id: stored.id.clone(),
            key: SigningKey::from_bytes(&stored.seed),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn sign(&self, message: &str) -> String {
        let signature = self.key.sign(message.as_bytes());

        BASE64_URL_SAFE_NO_PAD.encode(signature.to_bytes())
    }

    pub fn has_signed(&self, message: &str, signature: &str) -> bool {
        let signature = BASE64_URL_SAFE_NO_PAD
            .decode(signature)
            .ok()
            .and_then(|signature| Signature::from_slice(&signature).ok());

        signature.is_some_and(|signature| {
            self.key
                .verifying_key()
                .verify_strict(message.as_bytes(), &signature)
                .is_ok()
        })
    }

    pub fn token(&self, username: &str, kind: TokenKind, now: SystemTime) -> Secret {
        let issued_at = seconds(now);

        let header = json!({"alg": ALGORITHM, "typ": TYPE, "kid": self.id});
        let claims = json!(Claims {
            iss: ISSUER.to_owned(),
            aud: AUDIENCE.to_owned(),
            iat: issued_at,
            exp: issued_at + kind.lifetime().as_secs(),
            username: username.to_owned(),
            token_type: kind,
        });

        let message = [header, claims]
            .map(|part| BASE64_URL_SAFE_NO_PAD.encode(part.to_string()))
            .join(".");
        let signature = self.sign(&message);

        Secret::new(format!("{message}.{signature}"))
    }
}

pub fn user_of<'a>(
    token: &Secret,
    kind: TokenKind,
    now: SystemTime,
    signer_of: impl FnOnce(&str) -> Option<&'a Signer>,
) -> Option<String> {
    let token = token.reveal();

    if token.len() > LONGEST_TOKEN {
        return None;
    }

    let (message, signature) = token.rsplit_once('.')?;
    let (header, claims) = message.split_once('.')?;

    let header: Header = decoded(header)?;
    let claims: Claims = decoded(claims)?;

    let signer = signer_of(&claims.username)?;

    let is_signed_by_us = header.alg == ALGORITHM
        && header.typ == TYPE
        && header.kid == signer.id
        && signer.has_signed(message, signature);

    let is_meant_for_now = claims.iss == ISSUER
        && claims.aud == AUDIENCE
        && claims.token_type == kind
        && seconds(now) < claims.exp;

    (is_signed_by_us && is_meant_for_now).then_some(claims.username)
}

fn decoded<T: DeserializeOwned>(part: &str) -> Option<T> {
    let bytes = BASE64_URL_SAFE_NO_PAD.decode(part).ok()?;

    serde_json::from_slice(&bytes).ok()
}

pub fn seconds(moment: SystemTime) -> u64 {
    moment
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Duration = Duration::from_hours(449_688);
    const HOUR: Duration = Duration::from_hours(1);
    const SECOND: Duration = Duration::from_secs(1);

    fn at(since_the_epoch: Duration) -> SystemTime {
        SystemTime::UNIX_EPOCH + since_the_epoch
    }

    fn signer(byte: u8) -> Signer {
        Signer::from_stored(&StoredKey {
            id: "the key".to_owned(),
            seed: [byte; 32],
        })
    }

    fn reads(token: &Secret, kind: TokenKind, now: SystemTime) -> Option<String> {
        let ours = signer(1);

        user_of(token, kind, now, |name| (name == "ada").then_some(&ours))
    }

    fn encoded(value: &serde_json::Value) -> String {
        BASE64_URL_SAFE_NO_PAD.encode(value.to_string())
    }

    fn signed(header: &serde_json::Value, claims: &serde_json::Value) -> Secret {
        let message = format!("{}.{}", encoded(header), encoded(claims));
        let signature = signer(1).key.sign(message.as_bytes());

        Secret::new(format!(
            "{message}.{}",
            BASE64_URL_SAFE_NO_PAD.encode(signature.to_bytes())
        ))
    }

    fn good_header() -> serde_json::Value {
        json!({"alg": "EdDSA", "typ": "JWT", "kid": "the key"})
    }

    fn good_claims() -> serde_json::Value {
        json!({
            "iss": "tiller",
            "aud": "Moonraker",
            "iat": NOW.as_secs(),
            "exp": (NOW + HOUR).as_secs(),
            "username": "ada",
            "token_type": "access"
        })
    }

    #[test]
    fn a_token_names_its_user_until_it_expires() {
        let access = signer(1).token("ada", TokenKind::Access, at(NOW));
        let refresh = signer(1).token("ada", TokenKind::Refresh, at(NOW));
        let ninety_days = HOUR * 24 * 90;

        for (token, kind, lifetime) in [
            (access, TokenKind::Access, HOUR),
            (refresh, TokenKind::Refresh, ninety_days),
        ] {
            let last = at(NOW + lifetime.checked_sub(SECOND).unwrap());

            assert_eq!(reads(&token, kind, at(NOW)).as_deref(), Some("ada"));
            assert_eq!(reads(&token, kind, last).as_deref(), Some("ada"));
            assert_eq!(reads(&token, kind, at(NOW + lifetime)), None);
        }
    }

    #[test]
    fn a_token_is_only_good_for_what_it_was_made_for() {
        let access = signer(1).token("ada", TokenKind::Access, at(NOW));
        let refresh = signer(1).token("ada", TokenKind::Refresh, at(NOW));
        let somebody = signer(1).token("bob", TokenKind::Access, at(NOW));

        assert_eq!(reads(&access, TokenKind::Refresh, at(NOW)), None);
        assert_eq!(reads(&refresh, TokenKind::Access, at(NOW)), None);
        assert_eq!(reads(&somebody, TokenKind::Access, at(NOW)), None);
    }

    #[test]
    fn a_token_of_another_key_or_algorithm_is_refused() {
        let foreign = signer(2).token("ada", TokenKind::Access, at(NOW));

        assert_eq!(reads(&foreign, TokenKind::Access, at(NOW)), None);
        assert!(
            reads(
                &signed(&good_header(), &good_claims()),
                TokenKind::Access,
                at(NOW)
            )
            .is_some()
        );

        for (field, value) in [
            ("alg", "none"),
            ("alg", "HS256"),
            ("alg", "eddsa"),
            ("typ", "none"),
            ("kid", "another key"),
        ] {
            let mut header = good_header();

            header[field] = json!(value);

            assert_eq!(
                reads(&signed(&header, &good_claims()), TokenKind::Access, at(NOW)),
                None,
                "{field} {value}"
            );
        }

        for (field, value) in [
            ("iss", json!("somebody")),
            ("aud", json!("somebody")),
            ("exp", json!("never")),
            ("exp", json!(null)),
            ("token_type", json!("any")),
        ] {
            let mut claims = good_claims();

            claims[field] = value;

            assert_eq!(
                reads(&signed(&good_header(), &claims), TokenKind::Access, at(NOW)),
                None,
                "{field}"
            );
        }
    }

    #[test]
    fn an_unsigned_or_altered_token_is_refused() {
        let unsigned_header = encoded(&json!({"alg": "none", "typ": "JWT", "kid": "the key"}));
        let claims = encoded(&good_claims());
        let mut later_claims = good_claims();

        later_claims["exp"] = json!((NOW + HOUR * 2).as_secs());

        let good = signer(1).token("ada", TokenKind::Access, at(NOW));
        let (_, signature) = good.reveal().rsplit_once('.').unwrap();

        for token in [
            String::new(),
            "..".to_owned(),
            "a.b.c".to_owned(),
            format!("{unsigned_header}.{claims}."),
            format!("{unsigned_header}.{claims}"),
            format!("{unsigned_header}.{claims}.{signature}"),
            format!(
                "{}.{}.{signature}",
                encoded(&good_header()),
                encoded(&later_claims)
            ),
            format!("{}A", good.reveal()),
            format!("{}.a", good.reveal()),
            "a".repeat(LONGEST_TOKEN + 1),
        ] {
            assert_eq!(
                reads(&Secret::new(&token), TokenKind::Access, at(NOW)),
                None,
                "{token}"
            );
        }
    }
}
