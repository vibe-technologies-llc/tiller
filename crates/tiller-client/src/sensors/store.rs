use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use tiller_protocol::calls::{
    sensors::{SensorList, SensorMeasurements, SensorValues, SensorsChanged},
    server::{ServerConfig, StoredSensor, TemperatureStore},
};

use super::unit::{Unit, believable, decimals_of, harmless};
use crate::{TemperatureHistory, reading_look::ReadingLook, reply::Reply};

const LONGEST_NAME: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    List,
    Units,
    Curves,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Parameter {
    pub(super) unit: Option<Unit>,
    pub(super) value: Option<f64>,
    pub(super) decimals: usize,
    pub(super) seen: Option<(f64, f64)>,
}

impl Parameter {
    fn take(&mut self, told: Option<f64>) {
        self.value = told.and_then(believable);

        if let Some(value) = self.value {
            self.saw(value);
        }
    }

    fn saw(&mut self, value: f64) {
        let (lowest, highest) = self.seen.unwrap_or((value, value));

        self.seen = Some((lowest.min(value), highest.max(value)));
        self.decimals = self.decimals.max(decimals_of(value));
    }

    pub(super) fn is_a_temperature(&self) -> bool {
        self.unit.as_ref().is_some_and(Unit::is_a_temperature)
    }
}

#[derive(Debug, Default)]
pub(super) struct Sensor {
    pub(super) name: String,
    pub(super) parameters: BTreeMap<String, Parameter>,
}

#[derive(Debug)]
pub struct Sensors {
    is_served: bool,
    is_old: bool,
    known: BTreeMap<String, Sensor>,
    history: TemperatureHistory,
    list: ReadingLook,
    units: ReadingLook,
    curves: ReadingLook,
    asked_about: BTreeSet<String>,
    revision: u64,
}

pub(super) fn key_of(sensor: &str, parameter: &str) -> String {
    format!("{}:{sensor}{parameter}", sensor.len())
}

impl Sensors {
    pub(crate) fn new(span: Duration) -> Self {
        Self {
            is_served: false,
            is_old: false,
            known: BTreeMap::new(),
            history: TemperatureHistory::new(span),
            list: ReadingLook::Due,
            units: ReadingLook::Done,
            curves: ReadingLook::Due,
            asked_about: BTreeSet::new(),
            revision: 0,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(super) fn all(&self) -> &BTreeMap<String, Sensor> {
        &self.known
    }

    pub(crate) fn history(&self) -> &TemperatureHistory {
        &self.history
    }

    pub(super) fn is_old(&self) -> bool {
        self.is_old
    }

    pub(crate) fn served_by(&mut self, is_served: bool) {
        self.is_served = is_served;

        if !is_served && !self.known.is_empty() {
            self.known.clear();
            self.changed();
        }
    }

    pub(crate) fn lost(&mut self) {
        self.list = ReadingLook::Due;
        self.units = ReadingLook::Done;
        self.curves = ReadingLook::Due;
        self.asked_about.clear();

        if !self.known.is_empty() {
            self.is_old = true;
            self.changed();
        }
    }

    pub(crate) fn try_again(&mut self) {
        self.list.again();
        self.curves.again();
    }

    pub(crate) fn leaves_live(&mut self) {
        self.curves.again();
    }

    pub(crate) fn interrupt(&mut self) {
        self.history.interrupt();
    }

    pub(crate) fn resume(&mut self, now: Duration) {
        self.history.resume(now);
    }

    pub(crate) fn record(&mut self, now: Duration) -> bool {
        if self.known.is_empty() {
            return false;
        }

        let current: Vec<_> = self
            .known
            .iter()
            .flat_map(|(id, sensor)| {
                sensor.parameters.iter().filter_map(|(name, parameter)| {
                    Some((key_of(id, name), reading_of(parameter.value?)))
                })
            })
            .collect();

        let has_grown = self.history.record(now, || {
            current
                .iter()
                .map(|(key, reading)| (key.as_str(), *reading))
                .collect()
        });

        has_grown
            && self
                .known
                .values()
                .flat_map(|sensor| sensor.parameters.values())
                .any(|parameter| !parameter.is_a_temperature())
    }

    pub(crate) fn next_reading(&mut self, is_live: bool) -> Option<Reading> {
        if !self.is_served {
            return None;
        }

        if self.list.begin() {
            return Some(Reading::List);
        }

        if self.units.begin() {
            return Some(Reading::Units);
        }

        let is_listed = self.list == ReadingLook::Done && self.units == ReadingLook::Done;

        (is_live && is_listed && !self.known.is_empty() && self.curves.begin())
            .then_some(Reading::Curves)
    }

    pub(crate) fn took_the_list(&mut self, reply: Reply<SensorList>) {
        self.list.end();

        let Reply::Told(list) = reply else {
            return;
        };

        let mut known = std::mem::take(&mut self.known);
        let mut lacks_units = false;

        self.known = list
            .sensors
            .into_iter()
            .map(|(id, status)| {
                let mut before = known.remove(&id).unwrap_or_default();
                let told = status.parameter_info;

                lacks_units |= told.is_none();

                let listed = told.iter().flatten().map(|info| info.name.clone());
                let names: BTreeSet<_> = listed
                    .chain(status.values.keys().cloned())
                    .chain(before.parameters.keys().filter(|_| told.is_none()).cloned())
                    .collect();
                let parameters = names
                    .into_iter()
                    .map(|name| {
                        let mut parameter = before.parameters.remove(&name).unwrap_or_default();

                        if let Some(info) = told.iter().flatten().find(|info| info.name == name) {
                            parameter.unit = info.units.as_deref().map(Unit::of);
                        }

                        parameter.take(status.values.get(&name).copied());
                        (name, parameter)
                    })
                    .collect();
                let name = harmless(&status.friendly_name, LONGEST_NAME);
                let name = if name.is_empty() {
                    harmless(&id, LONGEST_NAME)
                } else {
                    name
                };

                (id, Sensor { name, parameters })
            })
            .collect();

        self.is_old = false;

        if lacks_units {
            self.units.again();
        }

        self.changed();
    }

    pub(crate) fn took_the_units(&mut self, reply: Reply<ServerConfig>) {
        self.units.end();

        let Reply::Told(config) = reply else {
            return;
        };

        for (id, sensor) in &mut self.known {
            let Some(section) = config
                .config
                .get(&format!("sensor {id}"))
                .and_then(|section| section.as_object())
            else {
                continue;
            };

            for (option, written) in section {
                let Some(name) = option.strip_prefix("parameter_") else {
                    continue;
                };
                let parameter = sensor.parameters.entry(name.to_owned()).or_default();

                parameter.unit = written["units"].as_str().map(Unit::of);
            }
        }

        self.changed();
    }

    pub(crate) fn took_the_curves(&mut self, now: Duration, reply: Reply<SensorMeasurements>) {
        self.curves.end();

        let Reply::Told(mut curves) = reply else {
            return;
        };

        let mut store = TemperatureStore::new();

        for (id, sensor) in &mut self.known {
            let Some(mut measured) = curves.remove(id) else {
                continue;
            };

            for (name, parameter) in &mut sensor.parameters {
                let Some(values) = measured.remove(name).filter(|_| parameter.value.is_some())
                else {
                    continue;
                };
                let skipped = values.len().saturating_sub(self.history.capacity());

                let temperatures: Vec<_> = values
                    .into_iter()
                    .skip(skipped)
                    .map(|value| {
                        let value = believable(value)?;

                        parameter.saw(value);
                        Some(value)
                    })
                    .collect();

                store.insert(
                    key_of(id, name),
                    StoredSensor {
                        temperatures: Some(temperatures),
                        ..StoredSensor::default()
                    },
                );
            }
        }

        self.history.seed(now, &store);
        self.changed();
    }

    pub(crate) fn heard(&mut self, changed: &SensorsChanged) {
        if !self.is_served {
            return;
        }

        for (id, values) in changed {
            self.heard_of_one(id, values);
        }

        self.changed();
    }

    fn heard_of_one(&mut self, id: &str, values: &SensorValues) {
        let Some(sensor) = self.known.get_mut(id) else {
            if self.asked_about.insert(id.to_owned()) {
                self.list.again();
            }

            return;
        };

        for (name, parameter) in &mut sensor.parameters {
            parameter.take(values.get(name).copied());
        }

        let is_new = values
            .keys()
            .any(|name| !sensor.parameters.contains_key(name));

        if is_new {
            for (name, value) in values {
                sensor
                    .parameters
                    .entry(name.clone())
                    .or_default()
                    .take(Some(*value));
            }

            if self.asked_about.insert(format!("{id}\n")) {
                self.list.again();
            }
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}

fn reading_of(value: f64) -> crate::Reading {
    crate::Reading {
        temperature: Some(value),
        ..crate::Reading::default()
    }
}
