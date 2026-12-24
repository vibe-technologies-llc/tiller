use std::{
    fmt,
    hash::{BuildHasher as _, RandomState},
    time::Duration,
};

use tiller_client::{CloudflarePass, Likeness, SessionOptions};

use crate::{Address, Authorities};

pub struct LinkOptions {
    pub address: Address,
    pub away: Option<Address>,
    pub pass: Option<CloudflarePass>,
    pub likeness: Option<Likeness>,
    pub authorities: Authorities,
    pub session: SessionOptions,
    pub timing: Timing,
    pub roll: Box<dyn FnMut() -> u32 + Send>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timing {
    pub connecting: Duration,
    pub first_wait: Duration,
    pub longest_wait: Duration,
    pub settled_after: Duration,
    pub ping_after: Duration,
    pub silence: Duration,
    pub probe: Duration,
    pub farewell: Duration,
    pub home_alone: Duration,
    pub home_answers_within: Duration,
    pub look_home_first: Duration,
    pub look_home_longest: Duration,
    pub look_around: Duration,
}

impl LinkOptions {
    pub fn new(address: Address, session: SessionOptions) -> Self {
        Self {
            address,
            away: None,
            pass: None,
            likeness: None,
            authorities: Authorities::default(),
            session,
            timing: Timing::default(),
            roll: Box::new(roll),
        }
    }
}

impl fmt::Debug for LinkOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LinkOptions")
            .field("address", &self.address)
            .field("away", &self.away)
            .field("session", &self.session)
            .field("timing", &self.timing)
            .finish_non_exhaustive()
    }
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            connecting: Duration::from_secs(10),
            first_wait: Duration::from_millis(500),
            longest_wait: Duration::from_secs(15),
            settled_after: Duration::from_secs(10),
            ping_after: Duration::from_secs(4),
            silence: Duration::from_secs(12),
            probe: Duration::from_secs(3),
            farewell: Duration::from_secs(1),
            home_alone: Duration::from_secs(1),
            home_answers_within: Duration::from_secs(3),
            look_home_first: Duration::from_secs(5),
            look_home_longest: Duration::from_mins(1),
            look_around: Duration::from_secs(5),
        }
    }
}

fn roll() -> u32 {
    let [.., a, b, c, d] = RandomState::new().hash_one(()).to_ne_bytes();

    u32::from_ne_bytes([a, b, c, d])
}
