use std::{sync::Arc, time::Duration};

use axum::http::{HeaderMap, HeaderName};
use tiller_config::CloudflareSection;

use super::{DoorError, Voucher, assertion::Assertion, keys::TeamKeys};
use crate::{Limits, Moment, WayOut, access::is_reserved, hosts};

const ASSERTION: &str = "cf-access-jwt-assertion";
const CLOUDFLARES_PREFIX: &str = "cf-";
const AGAINST_LOOPS: &str = "cdn-loop";

const LONGEST_SESSION: Duration = Duration::from_hours(31 * 24);

pub struct CloudflareDoor {
    section: CloudflareSection,
    issuer: String,
    keys: Arc<TeamKeys>,
}

impl CloudflareDoor {
    pub fn new(section: CloudflareSection, way_out: WayOut, limits: &Limits) -> Self {
        let host = format!("{}.cloudflareaccess.com", section.team.as_str());

        Self {
            issuer: format!("https://{host}"),
            keys: Arc::new(TeamKeys::new(host, way_out, limits.clone())),
            section,
        }
    }

    pub fn is_asked_for(&self, headers: &HeaderMap) -> bool {
        hosts::named_in(headers).any(|name| self.section.host.is(&name))
    }

    pub async fn vouches_for(
        &self,
        headers: &HeaderMap,
        now: Moment,
    ) -> Result<Voucher, DoorError> {
        let mut sent = headers.get_all(ASSERTION).iter();

        let (sent, further) = (sent.next().ok_or(DoorError::NotVouchedFor)?, sent.next());

        if further.is_some() {
            return Err(DoorError::Unreadable);
        }

        let assertion = Assertion::read(sent.to_str().map_err(|_| DoorError::Unreadable)?)?;

        assertion.is_meant_for(&self.issuer, self.section.audience.as_str())?;

        let left = assertion.time_left(now.clock)?;
        let key = self.keys.find(assertion.key_id(), now.steady).await?;

        assertion.is_signed_with(&key)?;

        let name = assertion.names()?;

        if is_reserved(&name) {
            return Err(DoorError::NamesNobody);
        }

        Ok(Voucher::new(name, now.steady + left.min(LONGEST_SESSION)))
    }
}

pub fn came_through_cloudflare(headers: &HeaderMap) -> bool {
    headers
        .keys()
        .map(HeaderName::as_str)
        .any(|name| name.starts_with(CLOUDFLARES_PREFIX) || name == AGAINST_LOOPS)
}
