use std::{
    collections::HashMap,
    net::IpAddr,
    time::{Duration, Instant},
};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer as _, SigningKey};
use parking_lot::Mutex;
use tiller_protocol::calls::access::{PrinterProof, ProveIdentity};
use tiller_store::{PrinterSeed, Store};
use tokio::sync::OnceCell;

use super::{Access, AccessError, Moment, Visitor, attempts::household, random};
use crate::{ApiError, Limits, StoreWork};

#[derive(Default)]
pub(super) struct Identity {
    key: OnceCell<SigningKey>,
    requests: Mutex<Requests>,
}

#[derive(Default)]
struct Requests {
    since: Option<Instant>,
    total: usize,
    by_address: HashMap<IpAddr, usize>,
}

impl Requests {
    fn count(&mut self, now: Instant, address: IpAddr, limits: &Limits) -> Result<(), AccessError> {
        if now.duration_since(*self.since.get_or_insert(now)) >= Duration::from_secs(1) {
            self.since = Some(now);
            self.total = 0;
            self.by_address.clear();
        }

        if self.total >= limits.proofs_per_second || limits.proofs_per_address == 0 {
            return Err(AccessError::TooManyProofs);
        }

        let count = self.by_address.entry(household(address)).or_default();

        if *count >= limits.proofs_per_address {
            return Err(AccessError::TooManyProofs);
        }

        *count += 1;
        self.total += 1;
        Ok(())
    }
}

impl Access {
    pub(crate) async fn prove_identity(
        &self,
        store: &StoreWork,
        limits: &Limits,
        visitor: &Visitor,
        asked: &ProveIdentity,
        now: Moment,
    ) -> Result<PrinterProof, ApiError> {
        let message = asked.message().ok_or(AccessError::InvalidChallenge)?;

        self.identity
            .requests
            .lock()
            .count(now.steady, visitor.address(), limits)?;

        let key = self
            .identity
            .key
            .get_or_try_init(|| store.write(read_or_make))
            .await?;

        Ok(PrinterProof {
            public_key: BASE64_URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes()),
            signature: BASE64_URL_SAFE_NO_PAD.encode(key.sign(&message).to_bytes()),
        })
    }
}

fn read_or_make(store: &mut Store) -> Result<SigningKey, ApiError> {
    let seed = if let Some(seed) = store.printer_seed()? {
        seed
    } else {
        let seed = PrinterSeed(random::bytes().map_err(AccessError::NoRandomness)?);

        store.put_printer_seed(&seed)?;
        seed
    };

    Ok(SigningKey::from_bytes(&seed.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proofs_have_one_limit_per_household_and_one_for_everybody() {
        let mut requests = Requests::default();
        let now = Instant::now();
        let limits = Limits {
            proofs_per_address: 1,
            proofs_per_second: 2,
            ..Limits::default()
        };
        let one = "2001:db8:1::1".parse().unwrap();
        let beside = "2001:db8:1::2".parse().unwrap();
        let another = "192.0.2.1".parse().unwrap();
        let third = "192.0.2.2".parse().unwrap();

        requests.count(now, one, &limits).unwrap();

        assert!(matches!(
            requests.count(now, beside, &limits),
            Err(AccessError::TooManyProofs)
        ));

        requests.count(now, another, &limits).unwrap();

        assert!(matches!(
            requests.count(now, third, &limits),
            Err(AccessError::TooManyProofs)
        ));

        requests
            .count(now + Duration::from_secs(1), beside, &limits)
            .unwrap();
    }
}
