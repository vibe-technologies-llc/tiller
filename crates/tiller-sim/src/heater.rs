use serde_json::{Value, json};

use crate::{
    plant::{Element, SENSOR_PERIOD},
    refusal::Refusal,
};

const POWER_PER_DEGREE: f64 = 0.1;
const SETTLED_WITHIN_DEGREES: f64 = 1.0;
const SETTLED_BELOW_SLOPE: f64 = 0.1;

pub const COLDEST: f64 = 0.0;
pub const HOTTEST_EXTRUDER: f64 = 300.0;
pub const HOTTEST_BED: f64 = 120.0;
pub const COLDEST_EXTRUSION: f64 = 170.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaterName {
    Extruder,
    Bed,
}

#[derive(Clone, Debug)]
pub struct Heater {
    element: Element,
    highest: f64,
    reading: f64,
    slope: f64,
    target: f64,
    power: f64,
}

impl Heater {
    pub fn new(element: Element, highest: f64, reading: f64) -> Self {
        Self {
            element,
            highest,
            reading,
            slope: 0.0,
            target: 0.0,
            power: 0.0,
        }
    }

    pub fn aim(&mut self, degrees: f64) -> Result<(), Refusal> {
        if degrees != 0.0 && !(COLDEST..=self.highest).contains(&degrees) {
            return Err(Refusal::TemperatureOutOfRange {
                degrees,
                lowest: COLDEST,
                highest: self.highest,
            });
        }

        self.target = degrees;

        Ok(())
    }

    pub fn turn_off(&mut self) {
        self.target = 0.0;
    }

    pub fn cut_power(&mut self) {
        self.power = 0.0;
    }

    pub fn read(&mut self, temperature: f64) {
        self.slope = (temperature - self.reading) / SENSOR_PERIOD.as_secs_f64();
        self.reading = temperature;
        self.power = if self.target > 0.0 {
            let error = self.target - self.reading;

            (self.element.power_to_hold(self.target) + error * POWER_PER_DEGREE).clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.reading).abs() <= SETTLED_WITHIN_DEGREES
            && self.slope.abs() <= SETTLED_BELOW_SLOPE
    }

    pub fn reading(&self) -> f64 {
        self.reading
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn power(&self) -> f64 {
        self.power
    }

    pub fn status(&self) -> Value {
        json!({
            "temperature": rounded(self.reading, 2),
            "target": self.target,
            "power": rounded(self.power, 3)
        })
    }
}

#[derive(Clone, Debug)]
pub struct Sensor {
    reading: f64,
    lowest: f64,
    highest: f64,
}

impl Sensor {
    pub fn new(reading: f64) -> Self {
        Self {
            reading,
            lowest: reading,
            highest: reading,
        }
    }

    pub fn read(&mut self, temperature: f64) {
        self.reading = temperature;
        self.lowest = self.lowest.min(temperature);
        self.highest = self.highest.max(temperature);
    }

    pub fn status(&self) -> Value {
        json!({
            "temperature": rounded(self.reading, 2),
            "measured_min_temp": rounded(self.lowest, 2),
            "measured_max_temp": rounded(self.highest, 2)
        })
    }
}

pub fn rounded(number: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);

    (number * scale).round() / scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plant::{EXTRUDER_ELEMENT, Plant, Powers};

    #[test]
    fn a_heater_climbs_to_its_target_and_stays_there() {
        let mut plant = Plant::default();

        let mut heater = Heater::new(EXTRUDER_ELEMENT, HOTTEST_EXTRUDER, plant.extruder);
        let mut warmest = 0.0;

        heater.aim(215.0).unwrap();

        for _ in 0..4 * 120 {
            plant.spend_sensor_period(Powers {
                extruder: heater.power(),
                bed: 0.0,
            });
            heater.read(plant.extruder);
            warmest = f64::max(warmest, heater.reading());
        }

        assert!(heater.is_settled());
        assert!((heater.reading() - 215.0).abs() < 0.01);
        assert!(warmest < 216.0);
    }
}
