use std::{collections::VecDeque, time::Duration};

use crate::position::{EXTRUDER_AXIS, Position, between, travel};

const LONGEST_SEGMENT: Duration = Duration::from_hours(24);

#[derive(Clone, Copy, Debug)]
struct Segment {
    from: Position,
    to: Position,
    duration: Duration,
}

impl Segment {
    fn position(&self, spent: Duration) -> Position {
        between(self.from, self.to, spent.div_duration_f64(self.duration))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Velocity {
    pub toolhead: f64,
    pub extruder: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    queue: VecDeque<Segment>,
    spent: Duration,
    remaining: Duration,
    at: Position,
}

impl Motion {
    pub fn push(&mut self, from: Position, to: Position, seconds: f64) {
        let duration = Duration::try_from_secs_f64(seconds)
            .unwrap_or(LONGEST_SEGMENT)
            .min(LONGEST_SEGMENT);

        if duration.is_zero() {
            if self.queue.is_empty() {
                self.at = to;
            }

            return;
        }

        self.remaining += duration;
        self.queue.push_back(Segment { from, to, duration });
    }

    pub fn remaining(&self) -> Duration {
        self.remaining
    }

    pub fn is_moving(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn travel(&mut self, elapsed: Duration) {
        self.spent += elapsed;
        self.remaining = self.remaining.saturating_sub(elapsed);

        while let Some(segment) = self.queue.front() {
            if self.spent < segment.duration {
                self.at = segment.position(self.spent);
                return;
            }

            self.spent -= segment.duration;
            self.at = segment.to;
            self.queue.pop_front();
        }

        self.spent = Duration::ZERO;
    }

    pub fn halt(&mut self) {
        self.queue.clear();
        self.spent = Duration::ZERO;
        self.remaining = Duration::ZERO;
    }

    pub fn position(&self) -> Position {
        self.at
    }

    pub fn velocity(&self) -> Velocity {
        self.queue
            .front()
            .map_or_else(Velocity::default, |segment| {
                let seconds = segment.duration.as_secs_f64();

                Velocity {
                    toolhead: travel(segment.from, segment.to) / seconds,
                    extruder: (segment.to[EXTRUDER_AXIS] - segment.from[EXTRUDER_AXIS]) / seconds,
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Position = [0.0; 4];
    const MIDDLE: Position = [10.0, 0.0, 0.0, 1.0];
    const END: Position = [10.0, 20.0, 0.0, 1.0];

    #[test]
    fn the_toolhead_is_where_the_time_spent_has_taken_it() {
        let mut motion = Motion::default();

        motion.push(START, MIDDLE, 1.0);
        motion.push(MIDDLE, END, 2.0);
        motion.travel(Duration::from_millis(500));

        assert_eq!(motion.position(), [5.0, 0.0, 0.0, 0.5]);
        assert_eq!(
            motion.velocity(),
            Velocity {
                toolhead: 10.0,
                extruder: 1.0,
            }
        );

        motion.travel(Duration::from_millis(1500));

        assert_eq!(motion.position(), [10.0, 10.0, 0.0, 1.0]);
        assert_eq!(motion.remaining(), Duration::from_secs(1));

        motion.travel(Duration::from_secs(5));

        assert_eq!(motion.position(), END);
        assert_eq!(motion.velocity(), Velocity::default());
        assert!(!motion.is_moving());
    }
}
