use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    KlippyState,
    objects::{Heater, JobState},
};

const ROOM: f64 = 25.0;
const AS_GOOD_AS_THERE: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Idle,
    Heating,
    Printing,
    Paused,
    Failed,
    Done,
}

impl Stage {
    pub fn is_an_end(self) -> bool {
        matches!(self, Self::Failed | Self::Done)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct StageNow {
    pub stage: Stage,
    pub progress: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    BeforeWeLooked,
    Ago(Duration),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrinterSeen {
    pub klippy: KlippyState,
    pub job: JobState,
    pub has_extruded: bool,
    pub progress: f64,
    pub heaters: Vec<Heater>,
}

impl PrinterSeen {
    pub fn shows(&self) -> Option<StageNow> {
        let (stage, progress) = match self.klippy {
            KlippyState::Disconnected | KlippyState::Startup => return None,
            KlippyState::Shutdown | KlippyState::Error => (Stage::Failed, self.progress),
            KlippyState::Ready => self.shows_while_ready(),
        };

        Some(StageNow {
            stage,
            progress: if progress.is_nan() {
                0.0
            } else {
                progress.clamp(0.0, 1.0)
            },
        })
    }

    pub fn end(&self) -> Option<Stage> {
        match (self.klippy, self.job) {
            (KlippyState::Shutdown | KlippyState::Error, _)
            | (KlippyState::Ready, JobState::Error) => Some(Stage::Failed),

            (KlippyState::Ready, JobState::Complete) => Some(Stage::Done),
            _ => None,
        }
    }

    fn shows_while_ready(&self) -> (Stage, f64) {
        let warmth = self.warmth();

        match self.job {
            JobState::Printing => match warmth {
                Some(warmth) if !self.has_extruded => (Stage::Heating, warmth),
                _ => (Stage::Printing, self.progress),
            },

            JobState::Paused => (Stage::Paused, self.progress),

            JobState::Standby | JobState::Complete | JobState::Cancelled | JobState::Error
                if self.is_still_heating() =>
            {
                (Stage::Heating, warmth.unwrap_or_default())
            }

            JobState::Complete => (Stage::Done, 1.0),
            JobState::Error => (Stage::Failed, self.progress),
            JobState::Standby | JobState::Cancelled => (Stage::Idle, 0.0),
        }
    }

    fn is_still_heating(&self) -> bool {
        self.heaters.iter().any(|heater| {
            heater.is_heating() && heater.temperature < heater.target - AS_GOOD_AS_THERE
        })
    }

    #[allow(clippy::cast_precision_loss)]
    fn warmth(&self) -> Option<f64> {
        let shares = self
            .heaters
            .iter()
            .filter(|heater| heater.is_heating())
            .map(|heater| {
                let way = (heater.target - ROOM).max(1.0);

                ((heater.temperature - ROOM) / way).clamp(0.0, 1.0)
            })
            .collect::<Vec<_>>();

        (!shares.is_empty()).then(|| shares.iter().sum::<f64>() / shares.len() as f64)
    }
}

impl StageNow {
    #[must_use]
    pub fn once_an_end_is_old(self, ended: Ended, goes_out_after: Option<Duration>) -> Self {
        let is_over = match (ended, goes_out_after) {
            (Ended::BeforeWeLooked, _) => true,
            (Ended::Ago(ago), Some(after)) => ago >= after,
            (Ended::Ago(_), None) => false,
        };

        if self.stage.is_an_end() && is_over {
            Self::default()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heater(temperature: f64, target: f64) -> Heater {
        Heater {
            temperature,
            target,
            power: 0.0,
        }
    }

    fn ready(job: JobState) -> PrinterSeen {
        PrinterSeen {
            klippy: KlippyState::Ready,
            job,
            ..PrinterSeen::default()
        }
    }

    fn shown(seen: &PrinterSeen) -> (Stage, f64) {
        let now = seen.shows().unwrap();

        (now.stage, now.progress)
    }

    #[test]
    fn a_print_heats_until_it_has_extruded_and_then_shows_its_progress() {
        let mut seen = PrinterSeen {
            progress: 0.4,
            heaters: vec![heater(25.0, 225.0), heater(65.0, 65.0), heater(30.0, 0.0)],
            ..ready(JobState::Printing)
        };

        assert_eq!(shown(&seen), (Stage::Heating, 0.5));

        seen.heaters[0].temperature = 225.0;

        assert_eq!(shown(&seen), (Stage::Heating, 1.0));

        seen.has_extruded = true;
        seen.heaters[0].temperature = 150.0;

        assert_eq!(shown(&seen), (Stage::Printing, 0.4));
    }

    #[test]
    fn a_print_that_heats_nothing_shows_its_progress_from_the_start() {
        let seen = PrinterSeen {
            progress: 0.1,
            ..ready(JobState::Printing)
        };

        assert_eq!(shown(&seen), (Stage::Printing, 0.1));
    }

    #[test]
    fn heating_up_without_a_print_shows_until_it_is_warm() {
        let mut seen = PrinterSeen {
            heaters: vec![heater(125.0, 225.0)],
            ..ready(JobState::Standby)
        };

        assert_eq!(shown(&seen), (Stage::Heating, 0.5));

        seen.heaters[0].temperature = 222.0;

        assert_eq!(shown(&seen), (Stage::Idle, 0.0));
    }

    #[test]
    fn every_end_shows_as_what_it_is_and_a_cancelled_print_as_nothing() {
        assert_eq!(shown(&ready(JobState::Complete)), (Stage::Done, 1.0));
        assert_eq!(shown(&ready(JobState::Error)).0, Stage::Failed);
        assert_eq!(shown(&ready(JobState::Paused)).0, Stage::Paused);
        assert_eq!(shown(&ready(JobState::Cancelled)).0, Stage::Idle);
    }

    #[test]
    fn klipper_shut_down_is_a_failure_and_klipper_away_says_nothing() {
        let with = |klippy| PrinterSeen {
            klippy,
            ..ready(JobState::Printing)
        };

        assert_eq!(shown(&with(KlippyState::Shutdown)).0, Stage::Failed);
        assert_eq!(shown(&with(KlippyState::Error)).0, Stage::Failed);
        assert_eq!(with(KlippyState::Disconnected).shows(), None);
        assert_eq!(with(KlippyState::Startup).shows(), None);
    }

    #[test]
    fn numbers_that_are_none_never_come_through() {
        let seen = PrinterSeen {
            progress: f64::NAN,
            ..ready(JobState::Paused)
        };

        assert_eq!(shown(&seen), (Stage::Paused, 0.0));
    }

    #[test]
    fn an_end_goes_out_after_a_while_and_one_from_before_we_looked_at_once() {
        let after = Some(Duration::from_mins(10));
        let done = StageNow {
            stage: Stage::Done,
            progress: 1.0,
        };
        let paused = StageNow {
            stage: Stage::Paused,
            progress: 0.5,
        };

        let ago = |minutes| Ended::Ago(Duration::from_mins(minutes));

        assert_eq!(done.once_an_end_is_old(ago(9), after), done);
        assert_eq!(done.once_an_end_is_old(ago(10), after), StageNow::default());
        assert_eq!(done.once_an_end_is_old(ago(9000), None), done);
        assert_eq!(
            done.once_an_end_is_old(Ended::BeforeWeLooked, None),
            StageNow::default()
        );
        assert_eq!(paused.once_an_end_is_old(ago(9000), after), paused);
    }
}
