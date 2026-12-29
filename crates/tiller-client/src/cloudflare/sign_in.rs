use std::{fmt, time::Duration};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use form_urlencoded::{Serializer, parse};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;
use tiller_protocol::Secret;

use super::pass::{CloudflarePass, Renewal};
use crate::CloudflareError;

const CLIENT_NAME: &str = "tiller";
const CHALLENGE: &str = "S256";
const BEARER: &str = "bearer";
const DENIED: &str = "access_denied";
const LONGEST_WORDS: usize = 200;

pub struct CloudflareSignIn;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Entrance {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub registration_endpoint: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Post {
    pub kind: &'static str,
    pub body: String,
}

pub struct Errand {
    entrance: Entrance,
    client: String,
    resource: String,
    comes_back_to: String,
    state: String,
    verifier: String,
}

#[derive(Deserialize)]
struct Registered {
    client_id: String,
}

#[derive(Deserialize)]
struct Granted {
    access_token: Secret,
    token_type: String,
    expires_in: Option<u64>,
    refresh_token: Option<Secret>,
    refresh_token_expires_in: Option<u64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Refusal {
    error: String,
    error_description: String,
}

impl CloudflareSignIn {
    pub const HEADLINE: &str = "Sign in to Cloudflare to reach the printer from here";
    pub const WANTED: &str = "The printer does not answer at home, so you are probably away. \
                              Cloudflare lets in only whom it knows.";
    pub const SIGN_IN: &str = "Sign in to Cloudflare";
    pub const AGAIN: &str = "Sign in again";
    pub const ASKING: &str = "tiller is asking Cloudflare for its sign-in page.";
    pub const SIGN_OUT: &str = "Sign out of Cloudflare";
    pub const BROWSER: &str = "Your browser opens Cloudflare's page. Sign in there and let tiller in; \
                               this window goes on by itself.";
    pub const OPEN_AGAIN: &str = "Open the page again";
    pub const FORGOTTEN: &str = "tiller forgets its sign-in at Cloudflare. At home nothing changes. \
                                 Other devices stay signed in.";
    pub const NOT_DELETED: &str = "The sign-in at Cloudflare was not deleted";

    pub fn out_of(printer: &str) -> String {
        format!("{} for {printer}?", Self::SIGN_OUT)
    }
}

impl Entrance {
    pub const PATH: &str = "/.well-known/oauth-authorization-server";

    pub fn read(status: u16, body: &[u8]) -> Result<Self, CloudflareError> {
        if status != 200 {
            return Err(CloudflareError::NotOffered);
        }

        serde_json::from_slice(body).map_err(|_| CloudflareError::NotOffered)
    }

    pub fn registration(comes_back_to: &str) -> Post {
        let body = json!({
            "client_name": CLIENT_NAME,
            "redirect_uris": [comes_back_to],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
        });

        Post {
            kind: "application/json",
            body: body.to_string(),
        }
    }

    pub fn registered(status: u16, body: &[u8]) -> Result<String, CloudflareError> {
        if !matches!(status, 200 | 201) {
            return Err(CloudflareError::NotRegistered {
                words: words_of(body),
            });
        }

        read::<Registered>(body).map(|registered| registered.client_id)
    }
}

impl Errand {
    pub fn new(
        entrance: Entrance,
        client: String,
        resource: String,
        comes_back_to: String,
        [state, verifier]: [[u8; 32]; 2],
    ) -> Self {
        Self {
            entrance,
            client,
            resource,
            comes_back_to,
            state: BASE64_URL_SAFE_NO_PAD.encode(state),
            verifier: BASE64_URL_SAFE_NO_PAD.encode(verifier),
        }
    }

    pub fn page(&self) -> String {
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&self.verifier));

        let query = Serializer::new(String::new())
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.client)
            .append_pair("redirect_uri", &self.comes_back_to)
            .append_pair("resource", &self.resource)
            .append_pair("state", &self.state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", CHALLENGE)
            .finish();
        let page = &self.entrance.authorization_endpoint;
        let joint = if page.contains('?') { '&' } else { '?' };

        format!("{page}{joint}{query}")
    }

    pub fn is_answered_by(&self, query: &str) -> Result<Secret, CloudflareError> {
        let said = |name: &str| {
            let mut said = parse(query.as_bytes()).filter(|(key, _)| key == name);

            let first = said.next().map(|(_, value)| value.into_owned());

            first.filter(|_| said.next().is_none())
        };

        let state = said("state").unwrap_or_default();

        if !bool::from(state.as_bytes().ct_eq(self.state.as_bytes())) {
            return Err(CloudflareError::AnotherSignIn);
        }

        if said("iss").is_some_and(|issuer| issuer != self.entrance.issuer) {
            return Err(CloudflareError::AnotherIssuer);
        }

        match (said("error"), said("code")) {
            (Some(error), _) if error == DENIED => Err(CloudflareError::NotOnTheList),

            (Some(error), _) => Err(CloudflareError::Refused {
                words: shortened(&said("error_description").unwrap_or(error)),
            }),

            (None, Some(code)) if !code.is_empty() => Ok(Secret::new(code)),
            (None, _) => Err(CloudflareError::Unreadable),
        }
    }

    pub fn is_answered_by_link(&self, url: &str) -> Result<Secret, CloudflareError> {
        let (before, rest) = url.split_once('?').ok_or(CloudflareError::AnotherSignIn)?;

        if before != self.comes_back_to {
            return Err(CloudflareError::AnotherSignIn);
        }

        let query = rest.split_once('#').map_or(rest, |(query, _)| query);

        self.is_answered_by(query)
    }

    pub fn exchange(&self, code: &Secret) -> Post {
        form(&[
            ("grant_type", "authorization_code"),
            ("code", code.reveal()),
            ("redirect_uri", &self.comes_back_to),
            ("client_id", &self.client),
            ("code_verifier", &self.verifier),
            ("resource", &self.resource),
        ])
    }

    pub fn token_endpoint(&self) -> &str {
        &self.entrance.token_endpoint
    }

    pub fn granted(
        &self,
        status: u16,
        body: &[u8],
        now: Duration,
    ) -> Result<CloudflarePass, CloudflareError> {
        let granted = granted(status, body)?;

        let renewal = granted.refresh_token.map(|token| Renewal {
            token,
            ends: after(now, granted.refresh_token_expires_in),
            client: self.client.clone(),
            endpoint: self.entrance.token_endpoint.clone(),
            resource: self.resource.clone(),
        });

        Ok(CloudflarePass {
            token: granted.access_token,
            ends: after(now, granted.expires_in),
            renewal,
        })
    }
}

impl CloudflarePass {
    pub fn renewal(&self) -> Option<(&str, Post)> {
        let renewal = self.renewal.as_ref()?;

        let post = form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", renewal.token.reveal()),
            ("client_id", &renewal.client),
            ("resource", &renewal.resource),
        ]);

        Some((&renewal.endpoint, post))
    }

    pub fn renewed(
        &self,
        status: u16,
        body: &[u8],
        now: Duration,
    ) -> Result<Self, CloudflareError> {
        let granted = granted(status, body)?;

        let renewal = self.renewal.clone().map(|kept| Renewal {
            ends: after(now, granted.refresh_token_expires_in).or(kept.ends),
            token: granted.refresh_token.unwrap_or(kept.token),
            ..kept
        });

        Ok(Self {
            token: granted.access_token,
            ends: after(now, granted.expires_in),
            renewal,
        })
    }
}

impl fmt::Debug for Post {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Post")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Errand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Errand")
            .field("resource", &self.resource)
            .finish_non_exhaustive()
    }
}

fn form(pairs: &[(&str, &str)]) -> Post {
    Post {
        kind: "application/x-www-form-urlencoded",
        body: Serializer::new(String::new()).extend_pairs(pairs).finish(),
    }
}

fn granted(status: u16, body: &[u8]) -> Result<Granted, CloudflareError> {
    if status != 200 {
        return Err(CloudflareError::Refused {
            words: words_of(body),
        });
    }

    let granted: Granted = read(body)?;

    let can_be_sent = !granted.access_token.reveal().is_empty()
        && granted
            .access_token
            .reveal()
            .bytes()
            .all(|byte| byte.is_ascii_graphic());

    if can_be_sent && granted.token_type.eq_ignore_ascii_case(BEARER) {
        Ok(granted)
    } else {
        Err(CloudflareError::Unreadable)
    }
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, CloudflareError> {
    serde_json::from_slice(body).map_err(|_| CloudflareError::Unreadable)
}

fn words_of(body: &[u8]) -> String {
    let refusal: Refusal = serde_json::from_slice(body).unwrap_or_default();

    shortened(if refusal.error_description.is_empty() {
        &refusal.error
    } else {
        &refusal.error_description
    })
}

fn shortened(words: &str) -> String {
    words
        .chars()
        .filter(|letter| !letter.is_control())
        .take(LONGEST_WORDS)
        .collect()
}

fn after(now: Duration, seconds: Option<u64>) -> Option<Duration> {
    seconds.and_then(|seconds| now.checked_add(Duration::from_secs(seconds)))
}

#[cfg(test)]
mod tests;
