use tokio::time::Instant;

use crate::Timing;

#[derive(Clone, Debug)]
pub struct Vigil {
    timing: Timing,
    ping_at: Instant,
    answer_by: Instant,
}

impl Vigil {
    pub fn new(timing: Timing, now: Instant) -> Self {
        Self {
            ping_at: now + timing.ping_after,
            answer_by: now + timing.silence,
            timing,
        }
    }

    pub fn heard(&mut self, now: Instant) {
        *self = Self::new(self.timing.clone(), now);
    }

    pub fn doubted(&mut self, now: Instant) {
        self.ping_at = now;
        self.answer_by = self.answer_by.min(now + self.timing.probe);
    }

    pub fn pinged(&mut self, now: Instant) {
        self.ping_at = now + self.timing.ping_after;
    }

    pub fn ping_at(&self) -> Instant {
        self.ping_at
    }

    pub fn answer_by(&self) -> Instant {
        self.answer_by
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn timing() -> Timing {
        Timing {
            ping_after: Duration::from_secs(4),
            silence: Duration::from_secs(12),
            probe: Duration::from_secs(3),
            ..Timing::default()
        }
    }

    #[test]
    fn a_ping_does_not_put_off_the_silence_but_an_answer_does() {
        let start = Instant::now();
        let mut vigil = Vigil::new(timing(), start);

        vigil.pinged(start + Duration::from_secs(4));

        assert_eq!(vigil.ping_at(), start + Duration::from_secs(8));
        assert_eq!(vigil.answer_by(), start + Duration::from_secs(12));

        vigil.heard(start + Duration::from_secs(5));

        assert_eq!(vigil.ping_at(), start + Duration::from_secs(9));
        assert_eq!(vigil.answer_by(), start + Duration::from_secs(17));
    }

    #[test]
    fn a_doubted_connection_has_to_answer_soon_and_never_later_than_before() {
        let start = Instant::now();
        let mut vigil = Vigil::new(timing(), start);

        vigil.doubted(start + Duration::from_secs(1));

        assert_eq!(vigil.ping_at(), start + Duration::from_secs(1));
        assert_eq!(vigil.answer_by(), start + Duration::from_secs(4));

        vigil.doubted(start + Duration::from_secs(3));

        assert_eq!(vigil.answer_by(), start + Duration::from_secs(4));
    }
}
