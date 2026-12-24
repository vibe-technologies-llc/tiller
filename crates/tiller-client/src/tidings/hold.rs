use std::time::Duration;

pub const REST_BEFORE_A_HOLD_COUNTS: Duration = Duration::from_secs(10);

#[derive(Debug, Default)]
pub struct Hold {
    counts: bool,
    turning_since: Option<Duration>,
}

impl Hold {
    pub fn starting(counts: bool) -> Self {
        Self {
            counts,
            turning_since: None,
        }
    }

    pub fn now_counts(&mut self, is_held: bool, now: Duration) -> Option<Duration> {
        if is_held == self.counts {
            self.turning_since = None;
            return None;
        }

        let since = *self.turning_since.get_or_insert(now);

        if now < since + REST_BEFORE_A_HOLD_COUNTS {
            return None;
        }

        self.counts = is_held;
        self.turning_since = None;
        is_held.then_some(since)
    }

    pub fn settles_at(&self) -> Option<Duration> {
        self.turning_since
            .map(|since| since + REST_BEFORE_A_HOLD_COUNTS)
    }
}
