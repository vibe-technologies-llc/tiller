use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use tiller_protocol::calls::server::{StoredSensor, TemperatureStore};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub temperature: Option<f64>,
    pub target: Option<f64>,
    pub output: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct TemperatureHistory {
    capacity: usize,
    length: usize,
    newest_at: Option<Duration>,
    is_interrupted: bool,
    sensors: BTreeMap<String, VecDeque<Reading>>,
}

impl TemperatureHistory {
    pub const INTERVAL: Duration = Duration::from_secs(1);

    pub fn sensors(&self) -> impl Iterator<Item = &str> {
        self.sensors.keys().map(String::as_str)
    }

    pub fn readings(
        &self,
        object: &str,
    ) -> Option<impl DoubleEndedIterator<Item = &Reading> + ExactSizeIterator> {
        self.sensors.get(object).map(VecDeque::iter)
    }

    pub fn newest_at(&self) -> Option<Duration> {
        self.newest_at
    }

    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub(crate) fn new(span: Duration) -> Self {
        let seconds = usize::try_from(span.as_secs()).unwrap_or(usize::MAX);

        Self {
            capacity: seconds.max(1),
            length: 0,
            newest_at: None,
            is_interrupted: false,
            sensors: BTreeMap::new(),
        }
    }

    pub(crate) fn next_due(&self) -> Option<Duration> {
        self.newest_at.map(|at| at + Self::INTERVAL)
    }

    pub(crate) fn interrupt(&mut self) {
        self.is_interrupted = true;
    }

    pub(crate) fn resume(&mut self, now: Duration) {
        let was_interrupted = std::mem::take(&mut self.is_interrupted);

        if was_interrupted && self.newest_at.is_some() {
            self.record(now, Vec::new);
        }
    }

    pub(crate) fn record<'a>(
        &mut self,
        now: Duration,
        current: impl FnOnce() -> Vec<(&'a str, Reading)>,
    ) -> bool {
        let Some(newest_at) = self.newest_at else {
            self.newest_at = Some(now);
            self.push(1, current());

            return true;
        };

        let Some(elapsed) = now.checked_sub(newest_at) else {
            self.newest_at = Some(now);

            return false;
        };

        let seconds = elapsed.as_secs();

        if seconds == 0 {
            return false;
        }

        let steps = usize::try_from(seconds)
            .unwrap_or(usize::MAX)
            .min(self.capacity);

        self.newest_at = Some(newest_at + Duration::from_secs(seconds));
        self.push(steps, current());

        true
    }

    pub(crate) fn seed(&mut self, now: Duration, store: &TemperatureStore) {
        let length = store.values().map(measured).max().unwrap_or(0);

        if length == 0 {
            return;
        }

        self.length = length.min(self.capacity);
        self.newest_at = Some(now);
        self.sensors = store
            .iter()
            .map(|(name, stored)| (name.clone(), newest(stored, self.length)))
            .collect();
    }

    fn push(&mut self, steps: usize, current: Vec<(&str, Reading)>) {
        let known = self.length;

        self.length = (known + steps).min(self.capacity);

        for (name, reading) in current {
            let ring = self
                .sensors
                .entry(name.to_owned())
                .or_insert_with(|| gaps(known));

            ring.extend(std::iter::repeat_n(reading, steps));
        }

        for ring in self.sensors.values_mut() {
            if ring.len() < known + steps {
                ring.resize(known + steps, Reading::default());
            }

            ring.drain(..ring.len() - self.length);
        }
    }
}

fn gaps(count: usize) -> VecDeque<Reading> {
    std::iter::repeat_n(Reading::default(), count).collect()
}

fn measured(stored: &StoredSensor) -> usize {
    stored.temperatures.as_ref().map_or(0, Vec::len)
}

fn newest(stored: &StoredSensor, length: usize) -> VecDeque<Reading> {
    let output = stored.powers.as_ref().or(stored.speeds.as_ref());

    (0..length)
        .rev()
        .map(|age| Reading {
            temperature: aged(stored.temperatures.as_ref(), age),
            target: aged(stored.targets.as_ref(), age),
            output: aged(output, age),
        })
        .collect()
}

fn aged(values: Option<&Vec<Option<f64>>>, age: usize) -> Option<f64> {
    values?.iter().rev().nth(age).copied().flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const EXTRUDER: &str = "extruder";

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    fn at(temperature: f64) -> Reading {
        Reading {
            temperature: Some(temperature),
            ..Reading::default()
        }
    }

    fn temperatures(history: &TemperatureHistory, object: &str) -> Vec<Option<f64>> {
        history
            .readings(object)
            .unwrap()
            .map(|reading| reading.temperature)
            .collect()
    }

    #[test]
    fn one_reading_is_kept_for_every_second_that_passed() {
        let mut history = TemperatureHistory::new(seconds(4));

        for (moment, temperature) in [(0, 20.0), (1, 21.0), (4, 24.0)] {
            history.record(seconds(moment), || vec![(EXTRUDER, at(temperature))]);
        }

        assert!(!history.record(Duration::from_millis(4900), || unreachable!()));
        assert_eq!(
            temperatures(&history, EXTRUDER),
            [Some(21.0), Some(24.0), Some(24.0), Some(24.0)]
        );
        assert_eq!(history.newest_at(), Some(seconds(4)));
    }

    #[test]
    fn the_time_without_a_connection_is_a_gap() {
        let mut history = TemperatureHistory::new(seconds(10));

        history.record(seconds(0), || vec![(EXTRUDER, at(20.0))]);
        history.interrupt();
        history.resume(seconds(2));
        history.record(seconds(3), || vec![(EXTRUDER, at(23.0))]);

        assert_eq!(
            temperatures(&history, EXTRUDER),
            [Some(20.0), None, None, Some(23.0)]
        );
    }

    #[test]
    fn a_store_replaces_what_was_kept_and_shorter_sensors_end_at_the_same_moment() {
        let store: TemperatureStore = serde_json::from_value(json!({
            "extruder": {
                "temperatures": [1.0, 2.0, 3.0, 4.0],
                "targets": [0.0, 0.0, 9.0, 9.0],
                "powers": [0.0, 0.0, 0.5, 1.0]
            },
            "temperature_fan box": {"temperatures": [7.0], "speeds": [0.3]}
        }))
        .unwrap();
        let mut history = TemperatureHistory::new(seconds(3));

        history.record(seconds(0), || vec![(EXTRUDER, at(99.0))]);
        history.seed(seconds(5), &store);

        let last = history.readings(EXTRUDER).unwrap().next_back();

        assert_eq!(
            temperatures(&history, EXTRUDER),
            [Some(2.0), Some(3.0), Some(4.0)]
        );
        assert_eq!(
            temperatures(&history, "temperature_fan box"),
            [None, None, Some(7.0)]
        );
        assert_eq!(
            last,
            Some(&Reading {
                temperature: Some(4.0),
                target: Some(9.0),
                output: Some(1.0)
            })
        );
    }

    #[test]
    fn a_clock_set_back_does_not_stop_the_curve() {
        let mut history = TemperatureHistory::new(seconds(10));

        history.record(seconds(1000), || vec![(EXTRUDER, at(20.0))]);
        history.record(seconds(10), || vec![(EXTRUDER, at(21.0))]);
        history.record(seconds(11), || vec![(EXTRUDER, at(22.0))]);

        assert_eq!(temperatures(&history, EXTRUDER), [Some(20.0), Some(22.0)]);
    }
}
