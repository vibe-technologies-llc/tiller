use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::objects::CONFIGFILE;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct StatusTree(BTreeMap<String, Value>);

impl StatusTree {
    pub fn merge(&mut self, delta: Self) {
        for (object, fields) in delta.0 {
            match (self.0.get_mut(&object), fields) {
                (Some(Value::Object(known)), Value::Object(changed)) => known.extend(changed),

                (_, fields) => {
                    self.0.insert(object, fields);
                }
            }
        }
    }

    pub fn insert(&mut self, object: impl Into<String>, fields: Value) {
        self.0.insert(object.into(), fields);
    }

    pub fn raw(&self, object: &str) -> Option<&Value> {
        self.0.get(object)
    }

    pub fn read<T: DeserializeOwned>(&self, object: &str) -> Option<T> {
        T::deserialize(self.0.get(object)?).ok()
    }

    pub fn setting<T: DeserializeOwned>(&self, object: &str) -> Option<T> {
        let settings = self.0.get(CONFIGFILE)?.get("settings")?;

        T::deserialize(settings.get(object.to_lowercase())?).ok()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl FromIterator<(String, Value)> for StatusTree {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(entries: I) -> Self {
        Self(entries.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::objects::HeaterSettings;

    fn tree(value: Value) -> StatusTree {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_delta_changes_only_the_fields_it_carries() {
        let mut status = tree(json!({"extruder": {"temperature": 20.0, "target": 0.0}}));

        status.merge(tree(
            json!({"extruder": {"target": 215.0}, "fan": {"speed": 0.5}}),
        ));

        assert_eq!(
            status,
            tree(json!({
                "extruder": {"temperature": 20.0, "target": 215.0},
                "fan": {"speed": 0.5}
            }))
        );
    }

    #[test]
    fn names_come_in_the_same_order_however_the_server_sent_them() {
        let status = tree(json!({"temperature_sensor RPi": {}, "fan": {}, "extruder": {}}));

        let names: Vec<_> = status.names().collect();

        assert_eq!(names, ["extruder", "fan", "temperature_sensor RPi"]);
    }

    #[test]
    fn an_object_no_type_knows_is_kept_as_it_came() {
        let mut status = StatusTree::default();

        status.merge(tree(json!({"beacon model": {"last": [1, 2]}})));

        assert_eq!(status.raw("beacon model"), Some(&json!({"last": [1, 2]})));
    }

    #[test]
    fn the_settings_of_an_object_are_found_however_its_name_is_written() {
        let status = tree(json!({
            "heater_generic Chamber": {"temperature": 30.0},
            "configfile": {"settings": {"heater_generic chamber": {"max_temp": 80}}}
        }));

        let settings: HeaterSettings = status.setting("heater_generic Chamber").unwrap();

        assert_eq!(settings.max_temp, Some(80.0));
    }
}
