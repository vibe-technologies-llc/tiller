use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{Map, Value};
use tiller_protocol::{
    StatusTree,
    calls::server::{StoredSensor, TemperatureStore},
    objects::{HEATERS, Heaters},
};

const DECIMALS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Quantity {
    Temperature,
    Target,
    Power,
    Speed,
}

impl Quantity {
    const ALL: [Self; 4] = [Self::Temperature, Self::Target, Self::Power, Self::Speed];

    fn field(self) -> &'static str {
        match self {
            Self::Temperature => "temperature",
            Self::Target => "target",
            Self::Power => "power",
            Self::Speed => "speed",
        }
    }
}

type Series = VecDeque<Option<f64>>;

#[derive(Debug, Default)]
struct Sensor(BTreeMap<Quantity, Series>);

impl Sensor {
    fn record(&mut self, reported: Option<&Map<String, Value>>, capacity: usize) {
        for quantity in Quantity::ALL {
            let told = reported.and_then(|fields| fields.get(quantity.field()));

            if told.is_some() {
                self.0.entry(quantity).or_default();
            }

            let Some(series) = self.0.get_mut(&quantity) else {
                continue;
            };
            let value = match told {
                Some(told) => rounded(told),
                None => series.back().copied().flatten(),
            };

            series.push_back(value);

            while series.len() > capacity {
                series.pop_front();
            }
        }
    }

    fn series(&self, quantity: Quantity) -> Option<Vec<Option<f64>>> {
        let series = self.0.get(&quantity)?;

        Some(series.iter().copied().collect())
    }

    fn stored(&self) -> StoredSensor {
        StoredSensor {
            temperatures: self.series(Quantity::Temperature),
            targets: self.series(Quantity::Target),
            powers: self.series(Quantity::Power),
            speeds: self.series(Quantity::Speed),
        }
    }
}

fn rounded(value: &Value) -> Option<f64> {
    let number = value.as_f64()?;

    format!("{number:.DECIMALS$}").parse().ok()
}

#[derive(Debug)]
pub struct Temperatures {
    capacity: usize,
    listed: BTreeSet<String>,
    monitors: BTreeSet<String>,
    sensors: BTreeMap<String, Sensor>,
}

impl Temperatures {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            listed: BTreeSet::new(),
            monitors: BTreeSet::new(),
            sensors: BTreeMap::new(),
        }
    }

    pub fn listed(&self) -> &BTreeSet<String> {
        &self.listed
    }

    pub fn sample(&mut self, status: &StatusTree) {
        if let Some(heaters) = status.read::<Heaters>(HEATERS) {
            self.list(heaters);
        }

        for name in &self.listed {
            let reported = status.raw(name).and_then(Value::as_object);

            self.sensors
                .entry(name.clone())
                .or_default()
                .record(reported, self.capacity);
        }
    }

    pub fn stored(&self, include_monitors: bool) -> TemperatureStore {
        self.sensors
            .iter()
            .filter(|(_, sensor)| !sensor.0.is_empty())
            .filter(|(name, _)| include_monitors || !self.monitors.contains(*name))
            .map(|(name, sensor)| (name.clone(), sensor.stored()))
            .collect()
    }

    fn list(&mut self, heaters: Heaters) {
        self.monitors = heaters.available_monitors.iter().cloned().collect();
        self.listed = heaters
            .available_sensors
            .into_iter()
            .chain(heaters.available_monitors)
            .collect();
        self.sensors.retain(|name, _| self.listed.contains(name));
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn status(value: Value) -> StatusTree {
        serde_json::from_value(value).unwrap()
    }

    fn printer(extruder: f64) -> StatusTree {
        status(json!({
            "heaters": {
                "available_sensors": ["extruder", "temperature_fan box", "temperature_sensor pi"],
                "available_monitors": ["tmc2240 stepper_x"]
            },
            "extruder": {"temperature": extruder, "target": 0.0, "power": 0.0, "can_extrude": false},
            "temperature_fan box": {"temperature": 30.0, "target": 40.0, "speed": 0.5},
            "temperature_sensor pi": {"temperature": 41.0, "measured_max_temp": 50.0},
            "tmc2240 stepper_x": {"temperature": null, "run_current": 0.8}
        }))
    }

    fn told(temperatures: &Temperatures, include_monitors: bool) -> Value {
        serde_json::to_value(temperatures.stored(include_monitors)).unwrap()
    }

    fn extruder(temperatures: &Temperatures) -> Vec<Option<f64>> {
        temperatures.stored(false)["extruder"]
            .temperatures
            .clone()
            .unwrap()
    }

    #[test]
    fn each_sensor_has_the_series_it_reports_as_documented() {
        let mut temperatures = Temperatures::new(5);

        temperatures.sample(&printer(21.0));

        assert_eq!(
            told(&temperatures, false),
            json!({
                "extruder": {"temperatures": [21.0], "targets": [0.0], "powers": [0.0]},
                "temperature_fan box": {"temperatures": [30.0], "targets": [40.0], "speeds": [0.5]},
                "temperature_sensor pi": {"temperatures": [41.0]}
            })
        );
    }

    #[test]
    fn monitors_are_told_only_to_who_asks_for_them() {
        let mut temperatures = Temperatures::new(5);

        temperatures.sample(&printer(21.0));

        assert_eq!(
            told(&temperatures, true)["tmc2240 stepper_x"],
            json!({"temperatures": [null]})
        );
        assert!(told(&temperatures, false)["tmc2240 stepper_x"].is_null());
    }

    #[test]
    fn the_curve_grows_to_its_length_and_the_oldest_falls_out() {
        let mut temperatures = Temperatures::new(3);

        for reading in [20.0, 21.0, 22.0, 23.0, 24.0] {
            temperatures.sample(&printer(reading));
        }

        assert_eq!(
            extruder(&temperatures),
            [Some(22.0), Some(23.0), Some(24.0)]
        );
    }

    #[test]
    fn twenty_minutes_are_one_reading_a_second() {
        let mut temperatures = Temperatures::new(1200);

        for _ in 0..1300 {
            temperatures.sample(&printer(20.0));
        }

        assert_eq!(extruder(&temperatures).len(), 1200);
    }

    #[test]
    fn a_reading_is_rounded_to_two_places() {
        let mut temperatures = Temperatures::new(5);

        for reading in [21.054_9, 21.125, 214.999] {
            temperatures.sample(&printer(reading));
        }

        assert_eq!(
            extruder(&temperatures),
            [Some(21.05), Some(21.12), Some(215.0)]
        );
    }

    #[test]
    fn while_klipper_is_away_the_last_reading_goes_on() {
        let mut temperatures = Temperatures::new(5);

        temperatures.sample(&printer(21.0));
        temperatures.sample(&StatusTree::default());
        temperatures.sample(&status(json!({"webhooks": {"state": "startup"}})));

        assert_eq!(extruder(&temperatures), [Some(21.0); 3]);
    }

    #[test]
    fn a_sensor_klipper_no_longer_lists_is_forgotten_and_a_new_one_starts_short() {
        let mut temperatures = Temperatures::new(5);

        temperatures.sample(&printer(21.0));
        temperatures.sample(&status(json!({
            "heaters": {"available_sensors": ["extruder", "heater_bed"]},
            "extruder": {"temperature": 22.0, "target": 0.0, "power": 0.0},
            "heater_bed": {"temperature": 60.0, "target": 60.0, "power": 0.3}
        })));

        let stored = temperatures.stored(true);

        assert_eq!(
            stored.keys().collect::<Vec<_>>(),
            ["extruder", "heater_bed"]
        );
        assert_eq!(extruder(&temperatures), [Some(21.0), Some(22.0)]);
        assert_eq!(stored["heater_bed"].temperatures, Some(vec![Some(60.0)]));
    }

    #[test]
    fn nothing_is_kept_before_klipper_names_its_sensors() {
        let mut temperatures = Temperatures::new(5);

        temperatures.sample(&StatusTree::default());

        assert!(temperatures.stored(true).is_empty());
    }
}
