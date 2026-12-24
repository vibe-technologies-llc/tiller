use std::time::{Duration, Instant, SystemTime};

use serde_json::json;
use tiller_protocol::Secret;

use super::{
    Moment,
    tokens::{Signer, seconds},
};
use crate::{
    cameras::streamers::{AtStreamer, SignedPlace},
    until::until,
};

const SIGNED_FOR_OURS: &str = "tiller camera";
const SIGNED_FOR_A_STREAMER: &str = "tiller streamer";
const LONGEST_TOKEN: usize = 512;

#[derive(Clone, Copy)]
pub enum CameraSeen<'a> {
    Ours(&'a str),
    AtAStreamer(&'a AtStreamer),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenWritten {
    ByOurKey,
    LikeOurs,
    BySomebodyElse,
}

pub struct CameraPass {
    pub(super) key_id: String,
    until: Instant,
}

impl CameraPass {
    pub async fn runs_out(&self) {
        until(Some(self.until.into())).await;
    }
}

pub fn issue(signer: &Signer, camera: CameraSeen<'_>, now: SystemTime, lasts: Duration) -> Secret {
    let key_id = signer.id();
    let until = seconds(now + lasts);

    let signature = signer.sign(&what_is_signed(key_id, camera, until));

    Secret::new(format!("{key_id}.{until}.{signature}"))
}

pub fn pass_for<'a>(
    token: &Secret,
    camera: CameraSeen<'_>,
    now: Moment,
    signer_with: impl FnOnce(&str) -> Option<&'a Signer>,
) -> Option<CameraPass> {
    let Parts {
        key_id,
        until,
        signature,
    } = Parts::of(token)?;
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

pub struct Parts<'a> {
    pub key_id: &'a str,
    until: u64,
    signature: &'a str,
}

impl<'a> Parts<'a> {
    pub fn of(token: &'a Secret) -> Option<Self> {
        let token = token.reveal();

        if token.len() > LONGEST_TOKEN {
            return None;
        }

        let (key_id, rest) = token.split_once('.')?;
        let (until, signature) = rest.split_once('.')?;

        Some(Self {
            key_id,
            until: until.parse().ok()?,
            signature,
        })
    }
}

fn what_is_signed(key_id: &str, camera: CameraSeen<'_>, until: u64) -> String {
    match camera {
        CameraSeen::Ours(uid) => json!([SIGNED_FOR_OURS, key_id, uid, until]),

        CameraSeen::AtAStreamer(streamer) => {
            let SignedPlace { port, path, query } = streamer.as_signed();

            json!([SIGNED_FOR_A_STREAMER, key_id, port, path, query, until])
        }
    }
    .to_string()
}
