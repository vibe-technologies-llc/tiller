mod file;
mod history;
mod kinds;
mod url;
mod written;

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use self::written::WrittenSensor;
pub use self::{
    file::{SensorFile, SensorFolder},
    history::{HistoryField, HistoryStrategy, ReportedTotals},
    kinds::{
        FileSensor, HttpSensor, MqttSensor, SensorCredential, SensorKind, SensorParameter,
        SensorType,
    },
    url::SensorUrl,
};
use crate::TemperatureStoreSize;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(try_from = "WrittenSensor", into = "WrittenSensor")]
pub struct SensorSection {
    pub kind: SensorKind,
    pub friendly_name: Option<String>,
    pub parameters: BTreeMap<String, SensorParameter>,
    pub history: BTreeMap<String, HistoryField>,
    pub poll_interval: Duration,
    pub store_size: TemperatureStoreSize,
    written: Box<WrittenSensor>,
}

#[cfg(test)]
mod tests;
