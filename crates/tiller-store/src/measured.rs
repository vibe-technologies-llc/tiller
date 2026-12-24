use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Measured {
    pub provider: String,
    pub name: String,
    pub description: String,
    pub units: Option<String>,
    pub value: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tally: Option<Tally>,
}

impl Measured {
    #[must_use]
    pub fn without_its_tally(&self) -> Self {
        Self {
            tally: None,
            ..self.clone()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Tally {
    pub parameter: String,
    pub strategy: String,
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<f64>,
    #[serde(default)]
    pub count: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<f64>,
    #[serde(default)]
    pub reports_total: bool,
    #[serde(default)]
    pub reports_maximum: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<u8>,
}

impl Tally {
    pub fn rounded(&self, value: f64) -> f64 {
        self.precision
            .and_then(|places| {
                format!("{value:.places$}", places = usize::from(places))
                    .parse()
                    .ok()
            })
            .unwrap_or(value)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct MeasuredTotal {
    pub provider: String,
    pub field: String,
    pub maximum: Option<f64>,
    pub total: Option<f64>,
}

impl MeasuredTotal {
    pub fn is_of(&self, provider: &str, field: &str) -> bool {
        self.provider == provider && self.field == field
    }

    fn after(last: Option<&Self>, measured: &Measured, tally: &Tally) -> Option<Self> {
        let Some(value) = tally.value else {
            return last.cloned();
        };

        let maximum = last
            .and_then(|last| last.maximum)
            .map_or(value, |last| last.max(value));
        let total = value + last.and_then(|last| last.total).unwrap_or(0.0);

        (tally.reports_total || tally.reports_maximum).then(|| Self {
            provider: measured.provider.clone(),
            field: measured.name.clone(),
            maximum: tally.reports_maximum.then(|| tally.rounded(maximum)),
            total: tally.reports_total.then(|| tally.rounded(total)),
        })
    }
}

pub(crate) fn totals_after(last: &[MeasuredTotal], measured: &[Measured]) -> Vec<MeasuredTotal> {
    measured
        .iter()
        .filter_map(|measured| {
            let last = last
                .iter()
                .find(|total| total.is_of(&measured.provider, &measured.name));

            MeasuredTotal::after(last, measured, measured.tally.as_ref()?)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_rounded_as_moonraker_rounds_it() {
        for (value, precision, rounded) in [
            (0.125, Some(2), 0.12),
            (0.375, Some(2), 0.38),
            (2.5, Some(0), 2.0),
            (3.5, Some(0), 4.0),
            (2.675, Some(2), 2.67),
            (1e22, Some(3), 1e22),
            (0.1 + 0.2, Some(15), 0.3),
            (0.1 + 0.2, None, 0.1 + 0.2),
        ] {
            let tally = Tally {
                precision,
                ..Tally::default()
            };

            assert_eq!(
                tally.rounded(value).to_bits(),
                f64::to_bits(rounded),
                "{value} {precision:?}"
            );
        }
    }
}
