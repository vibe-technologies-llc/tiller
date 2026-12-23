use std::collections::HashMap;

use crate::{Action, Dial, Heater, Scale, Sensor, Session, format};

const WITHOUT_A_LIMIT: Scale = Scale {
    lowest: 0.0,
    highest: 500.0,
    step: 1.0,
    decimals: 0,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Thermal {
    pub object: String,
    pub name: String,
    pub scale: Option<Scale>,
    pub line: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownTemperature {
    pub temperature: String,
    pub target: f64,
    pub power: Option<String>,
    pub is_on: bool,
    pub is_old: bool,
}

impl Thermal {
    pub const LINES: usize = 6;

    pub fn all(session: &Session) -> Vec<Self> {
        let printer = session.known().printer;
        let (settable, watched): (Vec<_>, Vec<_>) = printer
            .sensors()
            .iter()
            .partition(|sensor| sensor.has_target());

        let mut all: Vec<_> = printer
            .heaters()
            .iter()
            .map(Self::from)
            .chain(settable.into_iter().map(Self::from))
            .chain(watched.into_iter().map(Self::from))
            .enumerate()
            .map(|(index, thermal)| Self {
                line: (index < Self::LINES).then_some(index),
                ..thermal
            })
            .collect();

        tell_apart(&mut all);
        all
    }

    pub fn set_to(&self, celsius: f64) -> Action {
        Action::SetTemperature {
            object: self.object.clone(),
            celsius,
        }
    }
}

impl From<&Heater> for Thermal {
    fn from(heater: &Heater) -> Self {
        Self {
            object: heater.object.clone(),
            name: heater.name.clone(),
            scale: Some(scale_of(heater.dial())),
            line: None,
        }
    }
}

impl From<&Sensor> for Thermal {
    fn from(sensor: &Sensor) -> Self {
        Self {
            object: sensor.object.clone(),
            name: sensor.name.clone(),
            scale: sensor.has_target().then(|| scale_of(sensor.dial())),
            line: None,
        }
    }
}

fn scale_of(dial: Option<Dial>) -> Scale {
    dial.map_or(WITHOUT_A_LIMIT, |dial| dial.scale)
}

fn tell_apart(thermals: &mut [Thermal]) {
    let mut counted: HashMap<String, usize> = HashMap::new();

    for thermal in thermals.iter() {
        *counted.entry(thermal.name.clone()).or_default() += 1;
    }

    for thermal in thermals {
        if counted[&thermal.name] > 1 {
            thermal.name.clone_from(&thermal.object);
        }
    }
}

impl ShownTemperature {
    pub fn of(session: &Session, object: &str) -> Self {
        let known = session.known();
        let printer = known.printer;
        let is_old = known.old_since.is_some();

        if let Some(heater) = printer.heater(object) {
            return Self {
                temperature: format::temperature(Some(heater.temperature)),
                target: heater.target,
                power: Some(format::percentage(heater.power)),
                is_on: heater.is_on(),
                is_old,
            };
        }

        let sensor = printer.sensor(object);
        let target = sensor.and_then(|sensor| sensor.target).unwrap_or_default();

        Self {
            temperature: format::temperature(sensor.and_then(|sensor| sensor.temperature)),
            target,
            power: printer.fan(object).map(|fan| format::percentage(fan.speed)),
            is_on: target > 0.0,
            is_old,
        }
    }
}
