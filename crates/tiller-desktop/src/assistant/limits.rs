use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub const VISITORS: usize = 4;
pub const REFUSALS_IN_A_ROW: u8 = 2;

pub const LAPSES_AFTER: Duration = Duration::from_secs(45);
pub const ARMED_AFTER: Duration = Duration::from_secs(1);
pub const CHECKED_WITHIN: Duration = Duration::from_secs(3);
pub const ANSWERED_WITHIN: Duration = Duration::from_secs(8);
pub const READ_WITHIN: Duration = Duration::from_secs(20);
pub const SETTLED_WITHIN: Duration = Duration::from_secs(4);
pub const READ_NO_MORE_AFTER: Duration = Duration::from_secs(180);
pub const CHECK_AWAITED_FOR: Duration = Duration::from_secs(12);
pub const CHECK_LOOKED_UP_EVERY: Duration = Duration::from_secs(1);

const A_MINUTE: Duration = Duration::from_secs(60);
const CALLS_A_MINUTE: usize = 120;
const QUESTIONS_AT_MOST: usize = 10;
const QUESTIONS_WITHIN: Duration = Duration::from_secs(300);

pub struct Allowance {
    most: usize,
    within: Duration,
    taken: VecDeque<Instant>,
}

impl Allowance {
    pub fn of_calls() -> Self {
        Self::new(CALLS_A_MINUTE, A_MINUTE)
    }

    pub fn of_questions() -> Self {
        Self::new(QUESTIONS_AT_MOST, QUESTIONS_WITHIN)
    }

    fn new(most: usize, within: Duration) -> Self {
        Self {
            most,
            within,
            taken: VecDeque::new(),
        }
    }

    pub fn take(&mut self, now: Instant) -> bool {
        while self
            .taken
            .front()
            .is_some_and(|then| now.duration_since(*then) >= self.within)
        {
            self.taken.pop_front();
        }

        let is_left = self.taken.len() < self.most;

        if is_left {
            self.taken.push_back(now);
        }

        is_left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_allowance_comes_back_with_time() {
        let mut allowance = Allowance::new(2, Duration::from_secs(10));
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);

        assert!(allowance.take(start));
        assert!(allowance.take(after(4)));
        assert!(!allowance.take(after(9)));
        assert!(allowance.take(after(10)));
        assert!(!allowance.take(after(13)));
    }
}
