use std::time::{Duration, Instant, SystemTime};

use serde_json::json;
use tiller_protocol::Secret;

use super::{
    Moment,
    tokens::{Signer, seconds},
};
use crate::until::until;

const SIGNED_FOR: &str = "tiller camera";
const LONGEST_TOKEN: usize = 512;

pub struct CameraPass {
    pub(super) key_id: String,
    until: Instant,
}

impl CameraPass {
    pub async fn runs_out(&self) {
        until(Some(self.until.into())).await;
    }
}

pub fn issue(signer: &Signer, camera: &str, now: SystemTime, lasts: Duration) -> Secret {
    let key_id = signer.id();
    let until = seconds(now + lasts);

    let signature = signer.sign(&what_is_signed(key_id, camera, until));

    Secret::new(format!("{key_id}.{until}.{signature}"))
}

pub fn pass_for<'a>(
    token: &Secret,
    camera: &str,
    now: Moment,
    signer_with: impl FnOnce(&str) -> Option<&'a Signer>,
) -> Option<CameraPass> {
    let token = token.reveal();

    if token.len() > LONGEST_TOKEN {
        return None;
    }

    let (key_id, rest) = token.split_once('.')?;
    let (until, signature) = rest.split_once('.')?;
    let until: u64 = until.parse().ok()?;
    let left = until
        .checked_sub(seconds(now.clock))
        .filter(|left| *left > 0)?;

    signer_with(key_id)?
        .has_signed(&what_is_signed(key_id, camera, until), signature)
        .then(|| CameraPass {
            key_id: key_id.to_owned(),
            until: now.steady + Duration::from_secs(left),
        })
}

fn what_is_signed(key_id: &str, camera: &str, until: u64) -> String {
    json!([SIGNED_FOR, key_id, camera, until]).to_string()
}
