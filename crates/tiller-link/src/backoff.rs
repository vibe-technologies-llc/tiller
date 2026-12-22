use std::time::Duration;

const FIRST: Duration = Duration::from_millis(500);
const LONGEST: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug)]
pub struct Backoff {
    next: Duration,
}

impl Backoff {
    pub fn wait(&mut self) -> Duration {
        let wait = self.next;

        self.next = (wait * 2).min(LONGEST);
        wait
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self { next: FIRST }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_to_a_limit_and_start_over_after_a_connection() {
        let mut backoff = Backoff::default();

        let waits: Vec<_> = (0..8).map(|_| backoff.wait()).collect();

        assert!(waits.is_sorted());
        assert_eq!(waits.last(), Some(&LONGEST));

        backoff.reset();

        assert_eq!(backoff.wait(), FIRST);
    }
}
