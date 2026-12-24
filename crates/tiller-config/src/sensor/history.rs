use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use serde::{Deserialize, Serialize};

use super::{
    SensorParameter,
    written::{LONGEST_UNITS, is_a_name, is_short_text},
};
use crate::ConfigError;

const LONGEST_DESCRIPTION: usize = 64;
const MOST_DECIMAL_PLACES: u8 = 15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryStrategy {
    #[default]
    Basic,
    Accumulate,
    Delta,
    Average,
    Maximum,
    Minimum,
    Collect,
}

impl HistoryStrategy {
    pub fn name(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Accumulate => "accumulate",
            Self::Delta => "delta",
            Self::Average => "average",
            Self::Maximum => "maximum",
            Self::Minimum => "minimum",
            Self::Collect => "collect",
        }
    }
}

impl Display for HistoryStrategy {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReportedTotals {
    pub total: bool,
    pub maximum: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryField {
    pub parameter: String,
    pub description: String,
    pub strategy: HistoryStrategy,
    pub units: Option<String>,
    pub init_tracker: bool,
    pub exclude_paused: bool,
    pub reports: ReportedTotals,
    pub precision: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WrittenHistoryField {
    parameter: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    strategy: Option<HistoryStrategy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    units: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    init_tracker: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_paused: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    report_total: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    report_maximum: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    precision: Option<u8>,
}

impl WrittenHistoryField {
    pub fn read(
        &self,
        name: &str,
        parameters: &BTreeMap<String, SensorParameter>,
    ) -> Result<HistoryField, ConfigError> {
        if !is_a_name(name) {
            return Err(ConfigError::SensorHistoryName {
                name: name.to_owned(),
            });
        }

        let Some(parameter) = parameters.get(&self.parameter) else {
            return Err(ConfigError::SensorHistoryParameter {
                field: name.to_owned(),
                parameter: self.parameter.clone(),
            });
        };

        if let Some(description) = &self.description
            && !is_short_text(description, LONGEST_DESCRIPTION)
        {
            return Err(ConfigError::SensorHistoryDescription {
                description: description.clone(),
            });
        }

        if let Some(units) = &self.units
            && !is_short_text(units, LONGEST_UNITS)
        {
            return Err(ConfigError::SensorUnits {
                units: units.clone(),
            });
        }

        if let Some(precision) = self.precision
            && precision > MOST_DECIMAL_PLACES
        {
            return Err(ConfigError::SensorHistoryPrecision {
                precision,
                most: MOST_DECIMAL_PLACES,
            });
        }

        Ok(HistoryField {
            parameter: self.parameter.clone(),
            description: self
                .description
                .clone()
                .unwrap_or_else(|| format!("{} tracker", self.parameter)),
            strategy: self.strategy.unwrap_or_default(),
            units: self.units.clone().or_else(|| parameter.units.clone()),
            init_tracker: self.init_tracker.unwrap_or_default(),
            exclude_paused: self.exclude_paused.unwrap_or_default(),
            reports: ReportedTotals {
                total: self.report_total.unwrap_or_default(),
                maximum: self.report_maximum.unwrap_or_default(),
            },
            precision: self.precision,
        })
    }
}
