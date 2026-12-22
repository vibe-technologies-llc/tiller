use std::{
    collections::VecDeque,
    net::IpAddr,
    time::{Duration, Instant},
};

use subtle::ConstantTimeEq as _;
use tiller_protocol::Secret;

use super::{AccessError, random, visitor::Pass};

const LIFETIME: Duration = Duration::from_secs(5);

struct Issued {
    token: Secret,
    address: IpAddr,
    until: Instant,
    pass: Pass,
}

pub struct OneShotTokens {
    issued: VecDeque<Issued>,
    most: usize,
}

impl OneShotTokens {
    pub fn new(most: usize) -> Self {
        Self {
            issued: VecDeque::new(),
            most,
        }
    }

    pub fn issue(
        &mut self,
        pass: Pass,
        address: IpAddr,
        now: Instant,
    ) -> Result<Secret, AccessError> {
        let token = Secret::new(random::base32_token()?);

        self.issued.retain(|issued| now < issued.until);

        if self.issued.len() >= self.most {
            self.issued.pop_front();
        }

        self.issued.push_back(Issued {
            token: token.clone(),
            address,
            until: now + LIFETIME,
            pass,
        });

        Ok(token)
    }

    pub fn redeem(&mut self, token: &Secret, address: IpAddr, now: Instant) -> Option<Pass> {
        let given = token.reveal().as_bytes();

        let found = self
            .issued
            .iter()
            .position(|issued| issued.token.reveal().as_bytes().ct_eq(given).into())?;
        let issued = self.issued.remove(found)?;

        (now < issued.until && issued.address == address).then_some(issued.pass)
    }
}
