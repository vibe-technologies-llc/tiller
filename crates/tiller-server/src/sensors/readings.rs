use std::collections::{BTreeMap, VecDeque};

use tiller_protocol::calls::sensors::SensorValues;

use super::Look;
use crate::api_error::in_full;

const MISSES_UNTIL_SILENT: u32 = 3;

#[derive(Debug)]
pub struct Readings {
    parameters: BTreeMap<String, Reading>,
    told: SensorValues,
    longest_curve: usize,
}

#[derive(Debug, Default)]
struct Reading {
    value: Option<f64>,
    misses: u32,
    trouble: Option<String>,
    curve: VecDeque<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    IsSilent { parameter: String, why: String },
    SpeaksAgain { parameter: String },
}

impl Reading {
    fn is_silent(&self) -> bool {
        self.value.is_none() && self.trouble.is_some()
    }

    fn take(&mut self, measured: Result<f64, String>) {
        match measured {
            Ok(value) => {
                self.value = Some(value);
                self.misses = 0;
                self.trouble = None;
            }

            Err(why) => {
                self.misses = self.misses.saturating_add(1);
                self.trouble = Some(why);

                if self.misses >= MISSES_UNTIL_SILENT {
                    self.value = None;
                }
            }
        }
    }
}

impl Readings {
    pub fn new<'a>(parameters: impl IntoIterator<Item = &'a String>, longest_curve: usize) -> Self {
        Self {
            parameters: parameters
                .into_iter()
                .map(|name| (name.clone(), Reading::default()))
                .collect(),
            told: SensorValues::new(),
            longest_curve,
        }
    }

    pub fn take(&mut self, look: Look) -> Vec<News> {
        let mut measured = look.map_err(|trouble| in_full(&trouble));

        self.parameters
            .iter_mut()
            .filter_map(|(parameter, reading)| {
                let value = match &mut measured {
                    Ok(values) => values
                        .remove(parameter)?
                        .map_err(|trouble| in_full(&trouble)),
                    Err(why) => Err(why.clone()),
                };
                let was_silent = reading.is_silent();

                reading.take(value);

                match (was_silent, reading.trouble.clone()) {
                    (false, Some(why)) if reading.is_silent() => Some(News::IsSilent {
                        parameter: parameter.clone(),
                        why,
                    }),
                    (true, None) => Some(News::SpeaksAgain {
                        parameter: parameter.clone(),
                    }),
                    _ => None,
                }
            })
            .collect()
    }

    pub fn is_worth_another_look(&self) -> bool {
        self.parameters
            .values()
            .any(|reading| (1..MISSES_UNTIL_SILENT).contains(&reading.misses))
    }

    pub fn values(&self) -> SensorValues {
        self.parameters
            .iter()
            .filter_map(|(name, reading)| Some((name.clone(), reading.value?)))
            .collect()
    }

    pub fn record(&mut self) -> Option<SensorValues> {
        for reading in self.parameters.values_mut() {
            let Some(value) = reading.value else {
                continue;
            };

            while reading.curve.len() >= self.longest_curve.max(1) {
                reading.curve.pop_front();
            }

            reading.curve.push_back(value);
        }

        let now = self.values();

        (now != self.told).then(|| {
            self.told.clone_from(&now);
            now
        })
    }

    pub fn curves(&self) -> BTreeMap<String, Vec<f64>> {
        self.parameters
            .iter()
            .filter(|(_, reading)| !reading.curve.is_empty())
            .map(|(name, reading)| (name.clone(), reading.curve.iter().copied().collect()))
            .collect()
    }

    pub fn troubles(&self) -> impl Iterator<Item = (&str, &str)> {
        self.parameters
            .iter()
            .filter(|(_, reading)| reading.is_silent())
            .filter_map(|(name, reading)| Some((name.as_str(), reading.trouble.as_deref()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::{SensorTrouble, Values};

    fn measured(value: f64) -> Values {
        Values::from([("temperature".to_owned(), Ok(value))])
    }

    fn missed() -> Look {
        Err(SensorTrouble::NotANumber)
    }

    fn readings(longest_curve: usize) -> Readings {
        Readings::new([&"temperature".to_owned()], longest_curve)
    }

    fn values(value: f64) -> SensorValues {
        SensorValues::from([("temperature".to_owned(), value)])
    }

    #[test]
    fn a_curve_grows_with_every_tick_and_forgets_its_oldest() {
        let mut readings = readings(3);

        for value in [20.0, 21.0, 22.0, 23.0] {
            readings.take(Ok(measured(value)));

            assert_eq!(readings.record(), Some(values(value)));
        }

        assert_eq!(readings.record(), None);
        assert_eq!(readings.curves()["temperature"], [22.0, 23.0, 23.0]);
    }

    #[test]
    fn a_value_outlasts_two_misses_and_is_gone_with_the_third() {
        let mut readings = readings(10);

        readings.take(Ok(measured(20.0)));
        readings.record();

        for _ in 0..2 {
            assert_eq!(readings.take(missed()), []);
            assert_eq!(readings.values(), values(20.0));
            assert!(readings.is_worth_another_look());
        }

        assert!(matches!(
            readings.take(missed()).as_slice(),
            [News::IsSilent { .. }]
        ));
        assert_eq!(readings.take(missed()), []);
        assert!(!readings.is_worth_another_look());
        assert_eq!(readings.record(), Some(SensorValues::new()));
        assert_eq!(readings.record(), None);
        assert_eq!(readings.curves()["temperature"], [20.0]);
        assert_eq!(readings.troubles().count(), 1);

        let speaks = readings.take(Ok(measured(21.0)));

        assert!(matches!(speaks.as_slice(), [News::SpeaksAgain { .. }]));
        assert_eq!(readings.troubles().count(), 0);
        assert_eq!(readings.record(), Some(values(21.0)));
    }

    #[test]
    fn one_that_never_spoke_says_so_at_once() {
        let mut readings = readings(10);

        assert_eq!(readings.take(missed()).len(), 1);
        assert_eq!(readings.record(), None);
        assert!(readings.curves().is_empty());
        assert_eq!(
            readings.troubles().collect::<Vec<_>>(),
            [("temperature", "what it gives is not a number")]
        );
    }
}
