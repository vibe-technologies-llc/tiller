use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Call;

pub type SensorValues = BTreeMap<String, f64>;

pub type SensorsChanged = BTreeMap<String, SensorValues>;

pub type SensorMeasurements = BTreeMap<String, BTreeMap<String, Vec<f64>>>;

fn numbers_alone<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SensorValues, D::Error> {
    BTreeMap::<String, Value>::deserialize(deserializer).map(of_the_numbers)
}

pub(crate) fn of_the_numbers(values: BTreeMap<String, Value>) -> SensorValues {
    values
        .into_iter()
        .filter_map(|(parameter, value)| Some((parameter, value.as_f64()?)))
        .collect()
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SensorSource {
    Http,
    File,
    Mqtt,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ParameterInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HistoryFieldInfo {
    pub field: String,
    pub provider: String,
    pub description: String,
    pub strategy: String,
    pub units: Option<String>,
    pub init_tracker: bool,
    pub exclude_paused: bool,
    pub report_total: bool,
    pub report_maximum: bool,
    pub precision: Option<i64>,
    pub parameter: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SensorStatus {
    pub id: String,
    pub friendly_name: String,
    #[serde(rename = "type")]
    pub source: SensorSource,
    #[serde(deserialize_with = "numbers_alone")]
    pub values: SensorValues,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_info: Option<Vec<ParameterInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_fields: Option<Vec<HistoryFieldInfo>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct SensorList {
    pub sensors: BTreeMap<String, SensorStatus>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListSensors {
    #[serde(default)]
    pub extended: bool,
}

impl Call for ListSensors {
    const METHOD: &'static str = "server.sensors.list";

    type Reply = SensorList;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetSensor {
    pub sensor: String,
    #[serde(default)]
    pub extended: bool,
}

impl Call for GetSensor {
    const METHOD: &'static str = "server.sensors.info";

    type Reply = SensorStatus;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GetSensorMeasurements {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor: Option<String>,
}

impl Call for GetSensorMeasurements {
    const METHOD: &'static str = "server.sensors.measurements";

    type Reply = SensorMeasurements;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_moonraker_documents_is_read_and_written_as_it_stands() {
        let list = json!({"sensors": {"sensor1": {
            "id": "sensor1",
            "friendly_name": "Sensor 1",
            "type": "mqtt",
            "values": {"value1": 0.0, "value2": 119.8},
            "parameter_info": [
                {"units": "kWh", "name": "value1"},
                {"units": "V", "name": "value2"}
            ],
            "history_fields": [{
                "field": "power_consumption",
                "provider": "sensor sensor1",
                "description": "Printer Power Consumption",
                "strategy": "delta",
                "units": "kWh",
                "init_tracker": true,
                "exclude_paused": false,
                "report_total": true,
                "report_maximum": true,
                "precision": 6,
                "parameter": "value1"
            }]
        }}});
        let measured = json!({"sensor1": {
            "value1": [3.1, 3.2, 3.0],
            "value2": [120.0, 120.0, 119.9]
        }});

        let read: SensorList = serde_json::from_value(list.clone()).unwrap();
        let curves: SensorMeasurements = serde_json::from_value(measured.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), list);
        assert_eq!(serde_json::to_value(curves).unwrap(), measured);
    }

    #[test]
    fn what_only_who_asks_for_more_is_told_is_left_out() {
        let short = json!({
            "id": "sensor1",
            "friendly_name": "Sensor 1",
            "type": "file",
            "values": {}
        });

        let read: SensorStatus = serde_json::from_value(short.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), short);
    }
}
