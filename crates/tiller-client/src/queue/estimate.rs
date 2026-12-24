use std::{ops::Range, time::Duration};

use tiller_protocol::calls::files::GcodeMetadata;

use super::PrintQueue;
use crate::{Clock, Session, format};

const ENDS_ARE_SHOWN_IN_STEPS_OF: u64 = 5 * 60;
const ABOUT: &str = "≈ ";
const AT_LEAST: &str = "at least ";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sum {
    pub total: f64,
    pub is_whole: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Needs {
    pub time: Sum,
    pub weight: Sum,
    pub length: Sum,
}

impl Sum {
    fn of(values: impl Iterator<Item = Option<f64>>) -> Self {
        let mut sum = Self {
            total: 0.0,
            is_whole: true,
        };

        for value in values {
            match value.filter(|value| value.is_finite() && *value > 0.0) {
                Some(value) => sum.total += value,
                None => sum.is_whole = false,
            }
        }

        sum
    }

    pub fn shown(self, words: impl Fn(f64) -> String) -> Option<String> {
        if self.total <= 0.0 {
            None
        } else if self.is_whole {
            Some(words(self.total))
        } else {
            Some(format!("{AT_LEAST}{}", words(self.total)))
        }
    }
}

impl Needs {
    pub fn of(queue: &PrintQueue, jobs: Range<usize>) -> Self {
        let sum = |value: fn(&GcodeMetadata) -> Option<f64>| {
            Sum::of(
                queue.jobs()[jobs.clone()]
                    .iter()
                    .map(|job| queue.details(&job.filename).and_then(value)),
            )
        };

        Self {
            time: sum(|file| file.details.estimated_time),
            weight: sum(|file| file.details.filament_weight_total),
            length: sum(|file| file.details.filament_total),
        }
    }

    pub fn filament(&self) -> Option<String> {
        let weight = || self.weight.shown(format::weight);
        let length = || self.length.shown(format::total_length);

        if self.weight.is_whole || !self.length.is_whole {
            weight().or_else(length)
        } else {
            length().or_else(weight)
        }
    }

    pub fn whole_time(&self) -> Option<Duration> {
        Duration::try_from_secs_f64(self.time.total)
            .ok()
            .filter(|_| self.time.is_whole)
    }
}

pub(super) fn duration(seconds: f64) -> String {
    Duration::try_from_secs_f64(seconds)
        .map_or_else(|_| format::UNKNOWN.to_owned(), format::duration)
}

pub(super) fn starts_at(session: &Session, now: Duration) -> Option<Duration> {
    if session.summary().is_trouble {
        return None;
    }

    let printer = session.printer();

    if !printer.has_a_job() {
        return Some(now);
    }

    printer
        .job()
        .time_left
        .best()
        .filter(|_| !printer.is_paused())
        .map(|left| now + left)
}

pub(super) fn ends_at(
    moment: Duration,
    now: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> String {
    let steps = moment.as_secs().div_ceil(ENDS_ARE_SHOWN_IN_STEPS_OF);
    let shown = Duration::from_secs(steps * ENDS_ARE_SHOWN_IN_STEPS_OF);

    format!("{ABOUT}{}", format::clock(shown, now, clock, seconds_east))
}
