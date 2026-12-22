use std::time::{Instant, SystemTime};

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub clock: SystemTime,
    pub steady: Instant,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            clock: SystemTime::now(),
            steady: Instant::now(),
        }
    }
}
