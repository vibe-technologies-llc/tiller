use std::collections::HashMap;

use serde_json::Value;
use tiller_config::{HistoryField, HistoryStrategy};
use tiller_protocol::calls::{history::AuxiliaryTotal, sensors::HistoryFieldInfo};
use tiller_store::{Measured, MeasuredTotal, Tally};

const MOST_COLLECTED: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Measurement {
    pub provider: String,
    pub parameter: String,
    pub value: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Printing,
    Paused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedField {
    pub provider: String,
    pub name: String,
    pub asked: HistoryField,
}

#[derive(Debug, Default)]
pub struct Tracking {
    fields: Vec<TrackedField>,
    present: HashMap<(String, String), f64>,
}

impl Tracking {
    pub fn of(fields: Vec<TrackedField>) -> Self {
        Self {
            fields,
            present: HashMap::new(),
        }
    }

    pub fn begin(&self) -> Vec<Measured> {
        self.fields
            .iter()
            .map(|field| {
                let place = (field.provider.clone(), field.asked.parameter.clone());

                field.begin(self.present.get(&place).copied())
            })
            .collect()
    }

    pub fn go_on(&self, left: &[Measured]) -> Vec<Measured> {
        let tracked = self.fields.iter().map(|field| {
            left.iter()
                .find(|measured| field.is_kept_in(measured))
                .and_then(|measured| field.go_on(measured))
                .unwrap_or_else(|| field.begin(None))
        });
        let not_asked_for_any_more = left
            .iter()
            .filter(|measured| !self.fields.iter().any(|field| field.is_kept_in(measured)))
            .map(Measured::without_its_tally);

        tracked.chain(not_asked_for_any_more).collect()
    }

    pub fn hear(&mut self, heard: &Measurement, job: Option<(&mut [Measured], Stage)>) {
        let place = (heard.provider.clone(), heard.parameter.clone());

        let Some(value) = heard.value else {
            self.present.remove(&place);
            return;
        };

        self.present.insert(place, value);

        let Some((measured, stage)) = job else {
            return;
        };

        for field in self.fields.iter().filter(|field| {
            field.provider == heard.provider && field.asked.parameter == heard.parameter
        }) {
            for measured in measured
                .iter_mut()
                .filter(|measured| field.is_kept_in(measured))
            {
                field.take(measured, value, stage);
            }
        }
    }
}

impl TrackedField {
    pub fn info(&self) -> HistoryFieldInfo {
        HistoryFieldInfo {
            field: self.name.clone(),
            provider: self.provider.clone(),
            description: self.asked.description.clone(),
            strategy: self.asked.strategy.name().to_owned(),
            units: self.asked.units.clone(),
            init_tracker: self.asked.init_tracker,
            exclude_paused: self.asked.exclude_paused,
            report_total: self.asked.reports.total,
            report_maximum: self.asked.reports.maximum,
            precision: self.asked.precision.map(i64::from),
            parameter: self.asked.parameter.clone(),
        }
    }

    pub fn total(&self, kept: &[MeasuredTotal]) -> Option<AuxiliaryTotal> {
        let reports = self.asked.reports;

        if !(reports.total || reports.maximum) || self.asked.strategy == HistoryStrategy::Collect {
            return None;
        }

        let kept = kept
            .iter()
            .find(|total| total.is_of(&self.provider, &self.name));
        let told =
            |is_reported: bool, value: Option<f64>| is_reported.then(|| value.unwrap_or(0.0));

        Some(AuxiliaryTotal {
            provider: self.provider.clone(),
            field: self.name.clone(),
            maximum: told(reports.maximum, kept.and_then(|total| total.maximum)),
            total: told(reports.total, kept.and_then(|total| total.total)),
        })
    }

    fn is_kept_in(&self, measured: &Measured) -> bool {
        measured.provider == self.provider && measured.name == self.name
    }

    fn begin(&self, present: Option<f64>) -> Measured {
        let start = present.filter(|_| self.asked.init_tracker);

        let (value, last) = match self.asked.strategy {
            HistoryStrategy::Basic => (start, None),
            HistoryStrategy::Delta => (Some(0.0), start),
            HistoryStrategy::Collect => (None, None),

            HistoryStrategy::Accumulate
            | HistoryStrategy::Average
            | HistoryStrategy::Maximum
            | HistoryStrategy::Minimum => (Some(start.unwrap_or(0.0)), None),
        };
        let is_an_extreme_already = start.is_some()
            && matches!(
                self.asked.strategy,
                HistoryStrategy::Maximum | HistoryStrategy::Minimum
            );

        self.told(Tally {
            value,
            last,
            count: u64::from(is_an_extreme_already),
            ..Tally::default()
        })
    }

    fn go_on(&self, left: &Measured) -> Option<Measured> {
        let tally = left.tally.clone().filter(|tally| {
            tally.parameter == self.asked.parameter && tally.strategy == self.asked.strategy.name()
        })?;

        Some(self.told(tally))
    }

    fn take(&self, measured: &mut Measured, value: f64, stage: Stage) {
        let Some(mut tally) = measured.tally.take() else {
            return;
        };
        let is_counted = stage == Stage::Printing || !self.asked.exclude_paused;

        if is_counted {
            self.count(&mut tally, value);
        }

        if self.asked.strategy == HistoryStrategy::Delta {
            tally.last = Some(value);
        }

        *measured = self.told(tally);
    }

    fn count(&self, tally: &mut Tally, value: f64) {
        let so_far = tally.value.unwrap_or(0.0);
        let is_the_first = tally.count == 0;

        tally.count += 1;

        tally.value = Some(match self.asked.strategy {
            HistoryStrategy::Basic => value,
            HistoryStrategy::Accumulate => so_far + value,
            HistoryStrategy::Delta => so_far + tally.last.map_or(0.0, |last| value - last),
            HistoryStrategy::Average => average(so_far, tally.count, value),
            HistoryStrategy::Maximum | HistoryStrategy::Minimum if is_the_first => value,
            HistoryStrategy::Maximum => so_far.max(value),
            HistoryStrategy::Minimum => so_far.min(value),

            HistoryStrategy::Collect => {
                collect(&mut tally.values, value);
                return;
            }
        });
    }

    fn told(&self, tally: Tally) -> Measured {
        let tally = Tally {
            parameter: self.asked.parameter.clone(),
            strategy: self.asked.strategy.name().to_owned(),
            reports_total: self.asked.reports.total,
            reports_maximum: self.asked.reports.maximum,
            precision: self.asked.precision,
            ..tally
        };
        let value = if self.asked.strategy == HistoryStrategy::Collect {
            tally
                .values
                .iter()
                .copied()
                .map(Value::from)
                .collect::<Vec<_>>()
                .into()
        } else {
            tally.value.map(|value| tally.rounded(value)).into()
        };

        Measured {
            provider: self.provider.clone(),
            name: self.name.clone(),
            description: self.asked.description.clone(),
            units: self.asked.units.clone(),
            value,
            tally: Some(tally),
        }
    }
}

#[allow(clippy::cast_precision_loss)]
fn average(so_far: f64, count: u64, value: f64) -> f64 {
    let count = count as f64;

    (so_far * (count - 1.0) + value) / count
}

fn collect(values: &mut Vec<f64>, value: f64) {
    if values.contains(&value) {
        return;
    }

    if values.len() == MOST_COLLECTED {
        values.remove(0);
    }

    values.push(value);
}

#[cfg(test)]
mod tests;
