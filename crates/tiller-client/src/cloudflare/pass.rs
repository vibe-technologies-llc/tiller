use std::{fmt, time::Duration};

use serde::{Deserialize, Serialize};
use tiller_protocol::Secret;

const RENEWED_BEFORE: Duration = Duration::from_mins(1);
const TOLD_BEFORE: Duration = Duration::from_mins(30);
const SECONDS_A_MINUTE: u64 = 60;

#[derive(Clone, Deserialize, Serialize)]
pub struct CloudflarePass {
    pub(super) token: Secret,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ends: Option<Duration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) renewal: Option<Renewal>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Renewal {
    pub token: Secret,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends: Option<Duration>,
    pub client: String,
    pub endpoint: String,
    pub resource: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoodFor {
    Now,
    Renewing,
    Nothing,
}

impl CloudflarePass {
    pub fn token(&self) -> &Secret {
        &self.token
    }

    pub fn secrets(&self) -> impl Iterator<Item = &Secret> {
        std::iter::once(&self.token).chain(self.renewal.as_ref().map(|renewal| &renewal.token))
    }

    pub fn good_for(&self, now: Duration) -> GoodFor {
        let is_good = self.ends.is_none_or(|ends| ends > now + RENEWED_BEFORE);
        let can_be_renewed = self
            .renewal
            .as_ref()
            .is_some_and(|renewal| renewal.ends.is_none_or(|ends| ends > now));

        if is_good {
            GoodFor::Now
        } else if can_be_renewed {
            GoodFor::Renewing
        } else if self.ends.is_some_and(|ends| ends > now) {
            GoodFor::Now
        } else {
            GoodFor::Nothing
        }
    }

    pub fn is_renewable(&self) -> bool {
        self.renewal.is_some()
    }

    pub fn renew_at(&self) -> Option<Duration> {
        self.renewal.as_ref()?;
        self.ends.map(|ends| ends.saturating_sub(RENEWED_BEFORE))
    }

    pub fn ends_for_good(&self) -> Option<Duration> {
        match &self.renewal {
            Some(renewal) => renewal.ends,
            None => self.ends,
        }
    }

    pub fn warning(&self, now: Duration) -> Option<String> {
        let left = self.ends_for_good()?.checked_sub(now)?;

        (left <= TOLD_BEFORE).then(|| match left.as_secs() / SECONDS_A_MINUTE {
            0 => "The sign-in at Cloudflare ends in less than a minute.".to_owned(),
            minutes => format!("The sign-in at Cloudflare ends in {minutes} min."),
        })
    }

    pub fn to_be_kept(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    pub fn from_what_was_kept(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

impl fmt::Debug for CloudflarePass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CloudflarePass")
            .field("ends", &self.ends)
            .field("is_renewable", &self.is_renewable())
            .finish_non_exhaustive()
    }
}
