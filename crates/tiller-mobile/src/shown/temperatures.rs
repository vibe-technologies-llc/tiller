use tiller_client::{Action, Heater, Sensor, format};

use crate::{PrinterControl, ShownButton, ShownDial, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTemperatures {
    pub is_old: bool,
    pub heaters: Vec<ShownHeater>,
    pub sensors: Vec<ShownSensor>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownHeater {
    pub id: String,
    pub name: String,
    pub temperature: String,
    pub target: String,
    pub is_on: bool,
    pub power_fraction: f64,
    pub power: String,
    pub dial: Option<ShownDial>,
    pub turn_off: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSensor {
    pub id: String,
    pub name: String,
    pub temperature: String,
    pub target: Option<String>,
    pub lowest_seen: Option<String>,
    pub highest_seen: Option<String>,
    pub dial: Option<ShownDial>,
}

impl ShownTemperatures {
    pub(crate) fn of(view: &View) -> Self {
        let printer = view.printer();

        Self {
            is_old: view.is_old(),
            heaters: printer
                .heaters()
                .iter()
                .map(|heater| ShownHeater::of(view, heater))
                .collect(),
            sensors: printer
                .sensors()
                .iter()
                .map(|sensor| ShownSensor::of(view, sensor))
                .collect(),
        }
    }
}

impl ShownHeater {
    fn of(view: &View, heater: &Heater) -> Self {
        let control = target_of(&heater.object);

        Self {
            id: heater.object.clone(),
            name: heater.name.clone(),
            temperature: format::temperature(Some(heater.temperature)),
            target: format::target(Some(view.desk.shown(&control, heater.target))),
            is_on: heater.is_on(),
            power_fraction: heater.power,
            power: format::percentage(heater.power),
            dial: heater.dial().map(|dial| view.dial(control, &dial)),
            turn_off: view.button(Action::SetTemperature {
                object: heater.object.clone(),
                celsius: 0.0,
            }),
        }
    }
}

impl ShownSensor {
    fn of(view: &View, sensor: &Sensor) -> Self {
        let control = target_of(&sensor.object);
        let seen = |celsius: Option<f64>| celsius.map(|celsius| format::temperature(Some(celsius)));

        Self {
            id: sensor.object.clone(),
            name: sensor.name.clone(),
            temperature: format::temperature(sensor.temperature),
            target: sensor
                .target
                .map(|target| format::target(Some(view.desk.shown(&control, target)))),
            lowest_seen: seen(sensor.lowest_seen),
            highest_seen: seen(sensor.highest_seen),
            dial: sensor.dial().map(|dial| view.dial(control, &dial)),
        }
    }
}

fn target_of(object: &str) -> PrinterControl {
    PrinterControl::Target {
        id: object.to_owned(),
    }
}
