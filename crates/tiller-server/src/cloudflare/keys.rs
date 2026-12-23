use std::{collections::HashMap, sync::Arc, time::Instant};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use parking_lot::RwLock;
use rsa::{BoxedUint, PublicKey, pkcs1v15::VerifyingKey};
use serde::Deserialize;
use serde_json::Value;
use sha2::Sha256;
use tokio::sync::Mutex;

use super::{DoorError, assertion::ALGORITHM};
use crate::{Limits, WayOut};

pub type Key = VerifyingKey<Sha256>;

const PATH: &str = "/cdn-cgi/access/certs";
const LARGEST_ANSWER: usize = 256 * 1024;
const MOST_KEYS: usize = 32;
const KIND: &str = "RSA";
const FOR_SIGNATURES: &str = "sig";

const LEAST_BITS: usize = 2048;
const MOST_BITS: usize = 4096;

#[derive(Deserialize)]
struct KeySet {
    keys: Vec<Value>,
}

#[derive(Deserialize)]
struct WrittenKey {
    kid: String,
    kty: String,
    alg: Option<String>,
    #[serde(rename = "use")]
    purpose: Option<String>,
    n: String,
    e: String,
}

#[derive(Default)]
struct Known {
    keys: HashMap<String, Key>,
    fetched: Option<Instant>,
}

#[derive(Clone, Copy)]
struct LastLook {
    at: Instant,
    outcome: Result<(), DoorError>,
}

pub struct TeamKeys {
    host: String,
    way_out: WayOut,
    limits: Limits,
    known: RwLock<Known>,
    last_look: Mutex<Option<LastLook>>,
}

impl TeamKeys {
    pub fn new(host: String, way_out: WayOut, limits: Limits) -> Self {
        Self {
            host,
            way_out,
            limits,
            known: RwLock::default(),
            last_look: Mutex::default(),
        }
    }

    pub async fn find(self: &Arc<Self>, id: &str, now: Instant) -> Result<Key, DoorError> {
        if let Some(key) = self.known(id) {
            if self.are_old(now) {
                tokio::spawn(self.clone().look(now));
            }

            return Ok(key);
        }

        let looked = tokio::spawn(self.clone().look(now))
            .await
            .map_err(|_| DoorError::KeysOutOfReach)?;

        match self.known(id) {
            Some(key) => Ok(key),
            None => Err(looked.err().unwrap_or(DoorError::UnknownKey)),
        }
    }

    fn known(&self, id: &str) -> Option<Key> {
        self.known.read().keys.get(id).cloned()
    }

    fn are_old(&self, now: Instant) -> bool {
        self.known.read().fetched.is_none_or(|fetched| {
            now.saturating_duration_since(fetched) >= self.limits.cloudflare_keys_stay_fresh
        })
    }

    async fn look(self: Arc<Self>, now: Instant) -> Result<(), DoorError> {
        let mut last = self.last_look.lock().await;

        if let Some(last) = &*last
            && now.saturating_duration_since(last.at) < self.limits.look_for_cloudflare_keys_every
        {
            return last.outcome;
        }

        let outcome = self.fetch(now).await;

        *last = Some(LastLook { at: now, outcome });
        outcome
    }

    async fn fetch(&self, now: Instant) -> Result<(), DoorError> {
        let answer = self
            .way_out
            .fetch(
                &self.host,
                PATH,
                LARGEST_ANSWER,
                self.limits.cloudflare_answer,
            )
            .await
            .map_err(|error| {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    host = self.host,
                    "the keys of cloudflare access were not fetched"
                );

                DoorError::KeysOutOfReach
            })?;

        let keys = keys_in(&answer);

        if keys.is_empty() {
            tracing::warn!(host = self.host, "cloudflare access named no key of use");

            return Err(DoorError::KeysOutOfReach);
        }

        tracing::debug!(count = keys.len(), "fetched the keys of cloudflare access");

        *self.known.write() = Known {
            keys,
            fetched: Some(now),
        };

        Ok(())
    }
}

fn keys_in(answer: &[u8]) -> HashMap<String, Key> {
    let written =
        serde_json::from_slice(answer).map_or_else(|_| Vec::new(), |set: KeySet| set.keys);

    written
        .into_iter()
        .take(MOST_KEYS)
        .filter_map(|key| serde_json::from_value(key).ok())
        .filter_map(|key: WrittenKey| Some((key.kid.clone(), usable(&key)?)))
        .collect()
}

fn usable(key: &WrittenKey) -> Option<Key> {
    let is_for_us = key.kty == KIND
        && key.alg.as_deref().is_none_or(|alg| alg == ALGORITHM)
        && key
            .purpose
            .as_deref()
            .is_none_or(|purpose| purpose == FOR_SIGNATURES);

    if !is_for_us {
        return None;
    }

    let number = |text: &str| {
        BASE64_URL_SAFE_NO_PAD
            .decode(text)
            .ok()
            .map(|bytes| BoxedUint::from_be_slice_vartime(&bytes))
    };

    PublicKey::new_with_size_limits(number(&key.n)?, number(&key.e)?, LEAST_BITS..=MOST_BITS)
        .ok()
        .map(Key::new)
}
