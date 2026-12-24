use std::collections::BTreeSet;

use serde_json::{Map, Value, json};
use tiller_firmware::Snapshot;
use tiller_protocol::{
    KlippyState,
    objects::{HEATERS, Heaters},
};

use super::printer::STATES;

const COMPONENTS: &str = "components";
const PLATFORM: &str = "platform";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thermometer {
    pub object: String,
    pub key: String,
}

impl Thermometer {
    pub fn all_in(snapshot: &Snapshot) -> Option<Vec<Self>> {
        if snapshot.state != KlippyState::Ready {
            return None;
        }

        let heaters = snapshot.status.read::<Heaters>(HEATERS)?;

        Some(Self::of_each(heaters.available_sensors))
    }

    fn of_each(objects: Vec<String>) -> Vec<Self> {
        let mut keys = BTreeSet::new();

        objects
            .into_iter()
            .map(|object| {
                let plain = key_of(&object);
                let mut key = plain.clone();
                let mut number = 1;

                while keys.contains(&key) {
                    number += 1;
                    key = format!("{plain}_{number}");
                }

                keys.insert(key.clone());

                Self { object, key }
            })
            .collect()
    }

    fn name(&self) -> String {
        match self.object.split_once(' ') {
            Some((_, name)) => name.replace('_', " "),
            None if self.object == "heater_bed" => "Bed".to_owned(),
            None if self.object == "extruder" => "Nozzle".to_owned(),
            None => self.object.replace('_', " "),
        }
    }
}

fn key_of(object: &str) -> String {
    object
        .chars()
        .map(|sign| {
            if sign.is_ascii_alphanumeric() {
                sign.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

pub struct Device {
    pub id: String,
    pub name: String,
    pub availability: String,
    pub state: String,
    pub picture: String,
}

impl Device {
    pub fn configuration(&self, thermometers: &[Thermometer], has_a_camera: bool) -> Value {
        let mut components = Map::new();

        let mut add = |key: &str, platform: &str, name: &str, mut options: Value| {
            options[PLATFORM] = json!(platform);
            options["name"] = json!(name);
            options["unique_id"] = json!(format!("tiller_{}_{key}", self.id));
            components.insert(key.to_owned(), options);
        };

        add(
            "state",
            "sensor",
            "State",
            json!({
                "device_class": "enum",
                "options": STATES,
                "value_template": "{{ value_json.state }}",
            }),
        );
        add(
            "file",
            "sensor",
            "File",
            json!({"value_template": "{{ value_json.file }}"}),
        );
        add(
            "progress",
            "sensor",
            "Progress",
            json!({
                "unit_of_measurement": "%",
                "value_template": "{{ value_json.progress }}",
            }),
        );
        add(
            "ends_at",
            "sensor",
            "Ends at",
            json!({
                "device_class": "timestamp",
                "value_template": "{{ value_json.ends_at }}",
            }),
        );

        for thermometer in thermometers {
            add(
                &format!("temperature_{}", thermometer.key),
                "sensor",
                &thermometer.name(),
                json!({
                    "device_class": "temperature",
                    "state_class": "measurement",
                    "unit_of_measurement": "°C",
                    "value_template":
                        format!("{{{{ value_json.temperatures['{}'] }}}}", thermometer.key),
                }),
            );
        }

        if has_a_camera {
            add(
                "camera",
                "image",
                "Camera",
                json!({"url_topic": self.picture}),
            );
        }

        json!({
            "device": {
                "identifiers": [format!("tiller_{}", self.id)],
                "name": self.name,
                "model": "Klipper 3D printer",
                "sw_version": env!("CARGO_PKG_VERSION"),
            },
            "origin": {"name": "tillerd", "sw_version": env!("CARGO_PKG_VERSION")},
            "availability": [{
                "topic": self.availability,
                "value_template": "{{ value_json.server }}",
                "payload_available": "online",
                "payload_not_available": "offline",
            }],
            "state_topic": self.state,
            COMPONENTS: components,
        })
    }
}

pub fn components_of(configuration: &Value) -> Map<String, Value> {
    configuration[COMPONENTS]
        .as_object()
        .cloned()
        .unwrap_or_default()
}

pub fn without_what_is_gone(present: &Value, known: &Map<String, Value>) -> Option<Value> {
    let mut farewell = present.clone();

    let components = farewell[COMPONENTS].as_object_mut()?;

    let gone = known
        .iter()
        .filter(|(key, _)| !components.contains_key(*key))
        .filter_map(|(key, component)| {
            let platform = component.get(PLATFORM)?;

            Some((key.clone(), json!({PLATFORM: platform})))
        })
        .collect::<Vec<_>>();

    if gone.is_empty() {
        return None;
    }

    components.extend(gone);

    Some(farewell)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thermometers(objects: &[&str]) -> Vec<Thermometer> {
        Thermometer::of_each(objects.iter().map(ToString::to_string).collect())
    }

    fn device() -> Device {
        Device {
            id: "a1".to_owned(),
            name: "voron".to_owned(),
            availability: "voron/moonraker/status".to_owned(),
            state: "voron/tiller/state".to_owned(),
            picture: "voron/tiller/camera".to_owned(),
        }
    }

    #[test]
    fn two_sensors_never_share_a_key() {
        let keys = thermometers(&["temperature_sensor a b", "temperature_sensor a_b"])
            .into_iter()
            .map(|thermometer| thermometer.key)
            .collect::<Vec<_>>();

        assert_eq!(keys, ["temperature_sensor_a_b", "temperature_sensor_a_b_2"]);
    }

    #[test]
    fn nothing_that_heats_moves_or_switches_is_offered() {
        let told = device().configuration(&thermometers(&["extruder", "heater_bed"]), true);

        let platforms = components_of(&told)
            .values()
            .map(|component| component["platform"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>();

        assert_eq!(platforms, BTreeSet::from(["image".into(), "sensor".into()]));
        assert!(!told.to_string().contains("command"));
    }

    #[test]
    fn what_is_gone_is_taken_back_once() {
        let before = device().configuration(&thermometers(&["extruder", "heater_bed"]), true);
        let now = device().configuration(&thermometers(&["extruder"]), false);

        let farewell = without_what_is_gone(&now, &components_of(&before)).unwrap();
        let components = components_of(&farewell);

        assert_eq!(
            components["temperature_heater_bed"],
            json!({"platform": "sensor"})
        );
        assert_eq!(components["camera"], json!({"platform": "image"}));
        assert_eq!(
            components["temperature_extruder"],
            components_of(&now)["temperature_extruder"]
        );
        assert!(without_what_is_gone(&now, &components_of(&now)).is_none());
    }
}
