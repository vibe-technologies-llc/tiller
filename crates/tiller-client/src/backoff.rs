use std::time::Duration;

const FIRST_FOR_A_PICTURE: Duration = Duration::from_secs(1);
const LONGEST_FOR_A_PICTURE: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug)]
pub struct Backoff {
    first: Duration,
    longest: Duration,
    next: Duration,
}

impl Backoff {
    pub fn new(first: Duration, longest: Duration) -> Self {
        Self {
            first,
            longest,
            next: first.min(longest),
        }
    }

    pub fn for_a_picture() -> Self {
        Self::new(FIRST_FOR_A_PICTURE, LONGEST_FOR_A_PICTURE)
    }

    pub fn wait(&mut self, roll: u32) -> Duration {
        let half = self.next / 2;
        let share = f64::from(roll) / f64::from(u32::MAX);

        self.next = self.next.saturating_mul(2).min(self.longest);
        half + half.mul_f64(share)
    }

    pub fn reset(&mut self) {
        *self = Self::new(self.first, self.longest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Duration = Duration::from_millis(500);
    const LONGEST: Duration = Duration::from_secs(15);

    #[test]
    fn waits_grow_to_a_limit_and_start_over_after_a_connection() {
        let mut backoff = Backoff::new(FIRST, LONGEST);

        let waits: Vec<_> = (0..8).map(|_| backoff.wait(u32::MAX)).collect();

        assert!(waits.is_sorted());
        assert_eq!(waits.last(), Some(&LONGEST));

        backoff.reset();

        assert_eq!(backoff.wait(u32::MAX), FIRST);
    }

    #[test]
    fn the_roll_moves_a_wait_between_its_half_and_its_whole() {
        let backoff = Backoff::new(FIRST, LONGEST);

        let shortest = backoff.clone().wait(0);
        let middle = backoff.clone().wait(u32::MAX / 2);

        assert_eq!(shortest, FIRST / 2);
        assert!(shortest < middle && middle < FIRST);
    }
}
