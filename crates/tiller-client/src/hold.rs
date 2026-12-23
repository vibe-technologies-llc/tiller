use std::time::Duration;

const UNTIL_THE_PRINTER_REPORTS: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hold {
    #[default]
    Released,
    Dragged(f64),
    Sent(f64),
    Taken {
        value: f64,
        until: Duration,
    },
}

impl Hold {
    pub fn shown(self, reported: f64) -> f64 {
        match self {
            Self::Released => reported,
            Self::Dragged(value) | Self::Sent(value) | Self::Taken { value, .. } => value,
        }
    }

    pub fn taken(&mut self, now: Duration) {
        if let Self::Sent(value) = *self {
            *self = Self::Taken {
                value,
                until: now + UNTIL_THE_PRINTER_REPORTS,
            };
        }
    }

    pub fn refused(&mut self) {
        if let Self::Sent(_) = self {
            *self = Self::Released;
        }
    }

    pub fn settle(&mut self, now: Duration) -> Option<Duration> {
        let Self::Taken { until, .. } = *self else {
            return None;
        };

        let left = until.checked_sub(now).filter(|left| !left.is_zero());

        if left.is_none() {
            *self = Self::Released;
        }

        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORTED: f64 = 30.0;
    const ANSWERED: Duration = Duration::from_secs(5);

    fn shows(hold: Hold, expected: f64) -> bool {
        (hold.shown(REPORTED) - expected).abs() < f64::EPSILON
    }

    #[test]
    fn the_hand_wins_until_the_printer_has_answered_and_had_time_to_report() {
        let mut hold = Hold::Sent(70.0);

        assert!(shows(Hold::Released, REPORTED));
        assert!(shows(Hold::Dragged(70.0), 70.0));
        assert!(shows(hold, 70.0));

        hold.taken(ANSWERED);

        let early = ANSWERED + Duration::from_millis(200);

        assert_eq!(hold.settle(early), Some(Duration::from_millis(400)));
        assert!(shows(hold, 70.0));
        assert_eq!(hold.settle(ANSWERED + UNTIL_THE_PRINTER_REPORTS), None);
        assert!(shows(hold, REPORTED));
    }

    #[test]
    fn a_refusal_shows_what_the_printer_reports_at_once() {
        let mut hold = Hold::Sent(70.0);

        hold.refused();

        assert_eq!(hold, Hold::Released);
    }

    #[test]
    fn an_answer_to_an_earlier_value_does_not_pull_the_slider_from_the_hand() {
        let mut hold = Hold::Dragged(80.0);

        hold.taken(ANSWERED);
        hold.refused();

        assert_eq!(hold.settle(ANSWERED), None);
        assert_eq!(hold, Hold::Dragged(80.0));
    }

    #[test]
    fn a_value_sent_again_is_not_let_go_by_the_wait_of_the_one_before() {
        let mut hold = Hold::Sent(70.0);

        hold.taken(ANSWERED);
        hold = Hold::Sent(70.0);

        assert_eq!(hold.settle(ANSWERED + UNTIL_THE_PRINTER_REPORTS), None);
        assert_eq!(hold, Hold::Sent(70.0));
    }
}
