use std::{
    fmt::{self, Display, Formatter},
    time::Duration,
};

use thiserror::Error;
use tiller_machine::PowerAction;
use tiller_protocol::{KlippyState, objects::JobState};
use tokio::time::Instant;

use crate::print::{Reading, Sight, is_one_file_to_klipper};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CalledOff {
    #[error("another print has begun")]
    AnotherPrint,
    #[error("the print failed")]
    PrintFailed,
    #[error("Klipper is not there to say how the print ended")]
    KlipperAway,
    #[error("the print went on for more than {} min after it was asked", .after.as_secs() / 60)]
    TookTooLong { after: Duration },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    WaitUntil(Instant),
    GoAhead,
    CallOff(CalledOff),
}

#[derive(Clone, Copy, Debug)]
pub struct Patience {
    pub for_the_print: Duration,
    pub rest: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    SwitchOff(String),
    Computer(PowerAction),
}

impl Deed {
    pub fn is_the_last_to_be_done(&self) -> bool {
        matches!(self, Self::Computer(_))
    }

    pub fn takes_the_place_of(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Computer(_), Self::Computer(_)) => true,
            (Self::SwitchOff(device), Self::SwitchOff(other)) => device == other,
            _ => false,
        }
    }
}

impl Display for Deed {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::SwitchOff(device) => write!(formatter, "switch {device} off"),
            Self::Computer(action) => action.fmt(formatter),
        }
    }
}

#[derive(Debug)]
pub struct AfterPrint {
    pub deed: Deed,
    print: Reading,
    asked_at: Instant,
    ended_at: Option<Instant>,
    patience: Patience,
}

impl AfterPrint {
    pub fn new(deed: Deed, print: Reading, now: Instant, patience: Patience) -> Self {
        Self {
            deed,
            print,
            asked_at: now,
            ended_at: None,
            patience,
        }
    }

    pub fn file(&self) -> &str {
        &self.print.file
    }

    pub fn look(&mut self, sight: &Sight, is_a_print_on: bool, now: Instant) -> Step {
        match sight {
            Sight::Printing(reading) => self.follow(reading, now),

            Sight::NotPrinting { .. } if is_a_print_on => Step::CallOff(CalledOff::AnotherPrint),

            Sight::NotPrinting {
                klipper: KlippyState::Ready,
                last: Some(last),
            } => self.rest_after(last, now),

            Sight::NotPrinting { .. } | Sight::LetGo | Sight::Unclear => {
                Step::CallOff(CalledOff::KlipperAway)
            }
        }
    }

    fn follow(&mut self, reading: &Reading, now: Instant) -> Step {
        let is_the_same_print = self.ended_at.is_none()
            && is_one_file_to_klipper(&self.print.file, &reading.file)
            && reading.stats.total_duration >= self.print.stats.total_duration;

        if !is_the_same_print {
            return Step::CallOff(CalledOff::AnotherPrint);
        }

        let last_moment = self.asked_at + self.patience.for_the_print;

        if now >= last_moment {
            return Step::CallOff(CalledOff::TookTooLong {
                after: self.patience.for_the_print,
            });
        }

        self.print = reading.clone();

        Step::WaitUntil(last_moment)
    }

    fn rest_after(&mut self, last: &Reading, now: Instant) -> Step {
        if last.stats.state == JobState::Error {
            return Step::CallOff(CalledOff::PrintFailed);
        }

        let rested_at = *self.ended_at.get_or_insert(now) + self.patience.rest;

        if now >= rested_at {
            Step::GoAhead
        } else {
            Step::WaitUntil(rested_at)
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::objects::PrintStats;

    use super::*;

    const PATIENCE: Patience = Patience {
        for_the_print: Duration::from_mins(60),
        rest: Duration::from_secs(5),
    };

    fn reading(file: &str, state: JobState, total_duration: f64) -> Reading {
        Reading {
            file: file.to_owned(),
            stats: PrintStats {
                state,
                total_duration,
                ..PrintStats::default()
            },
            eventtime: 0.0,
        }
    }

    fn printing(file: &str, total_duration: f64) -> Sight {
        Sight::Printing(reading(file, JobState::Printing, total_duration))
    }

    fn over(state: JobState) -> Sight {
        Sight::NotPrinting {
            klipper: KlippyState::Ready,
            last: Some(reading("a.gcode", state, 100.0)),
        }
    }

    fn asked_during_a_print() -> (AfterPrint, Instant) {
        let now = Instant::now();
        let print = reading("a.gcode", JobState::Printing, 90.0);

        (
            AfterPrint::new(Deed::Computer(PowerAction::ShutDown), print, now, PATIENCE),
            now,
        )
    }

    #[tokio::test]
    async fn the_power_waits_for_the_end_of_the_print_and_for_the_last_moves_after_it() {
        for end in [JobState::Complete, JobState::Cancelled, JobState::Standby] {
            let (mut wish, now) = asked_during_a_print();
            let end_at = now + Duration::from_mins(20);

            assert_eq!(
                wish.look(&printing("a.gcode", 95.0), true, now),
                Step::WaitUntil(now + PATIENCE.for_the_print)
            );
            assert_eq!(
                wish.look(&over(end), false, end_at),
                Step::WaitUntil(end_at + PATIENCE.rest)
            );
            assert_eq!(
                wish.look(&over(JobState::Standby), false, end_at + PATIENCE.rest),
                Step::GoAhead
            );
        }
    }

    #[tokio::test]
    async fn whatever_begins_a_print_calls_it_off() {
        let another = Step::CallOff(CalledOff::AnotherPrint);

        for (sight, is_a_print_on) in [
            (printing("b.gcode", 95.0), true),
            (printing("a.gcode", 1.0), true),
            (over(JobState::Complete), true),
        ] {
            let (mut wish, now) = asked_during_a_print();

            assert_eq!(wish.look(&sight, is_a_print_on, now), another);
        }

        let (mut wish, now) = asked_during_a_print();

        wish.look(&over(JobState::Complete), false, now);

        assert_eq!(wish.look(&printing("a.gcode", 101.0), true, now), another);
    }

    #[tokio::test]
    async fn an_end_that_is_none_calls_it_off() {
        let shut_down = Sight::NotPrinting {
            klipper: KlippyState::Shutdown,
            last: None,
        };

        for (sight, why) in [
            (over(JobState::Error), CalledOff::PrintFailed),
            (shut_down, CalledOff::KlipperAway),
            (Sight::LetGo, CalledOff::KlipperAway),
            (Sight::Unclear, CalledOff::KlipperAway),
        ] {
            let (mut wish, now) = asked_during_a_print();

            assert_eq!(wish.look(&sight, false, now), Step::CallOff(why));
        }
    }

    #[tokio::test]
    async fn a_print_that_outlasts_the_patience_calls_it_off() {
        let (mut wish, now) = asked_during_a_print();
        let later = now + PATIENCE.for_the_print;

        assert_eq!(
            wish.look(&printing("a.gcode", 4000.0), true, later),
            Step::CallOff(CalledOff::TookTooLong {
                after: PATIENCE.for_the_print
            })
        );
    }
}
