use std::time::Duration;

use super::{
    store::{Parameter, Sensors, key_of},
    unit::{Unit, harmless},
};
use crate::{Chart, Degrees, Plot, Session, Stroke, Thermal, chart, format};

const LONGEST_PARAMETER: usize = 40;
const NO_VALUE: &str = "no value";

#[derive(Clone, Debug, PartialEq)]
pub struct SensorRow {
    pub key: String,
    pub name: String,
    pub value: String,
    pub room: usize,
    pub line: Option<usize>,
    pub is_silent: bool,
    pub is_old: bool,
    pub trace: Option<SensorTrace>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SensorReading {
    pub name: String,
    pub value: Option<f64>,
    pub unit: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SensorTrace {
    pub strokes: Vec<Stroke>,
    pub range: String,
    pub words: String,
}

pub(crate) struct Listed<'a> {
    pub(crate) key: String,
    pub(crate) name: String,
    pub(super) parameter: &'a Parameter,
    pub(crate) line: Option<usize>,
}

impl Listed<'_> {
    pub(crate) fn unit(&self) -> Option<&Unit> {
        self.parameter.unit.as_ref()
    }
}

pub(crate) fn listed(session: &Session) -> Vec<Listed<'_>> {
    let sensors = session.sensors();
    let mut line = None;
    let all = sensors.all();
    let is_shared = |name: &str| all.values().filter(|other| other.name == name).count() > 1;

    all.iter()
        .flat_map(|(id, sensor)| {
            let name = if is_shared(&sensor.name) {
                format!("{} ({})", sensor.name, harmless(id, LONGEST_PARAMETER))
            } else {
                sensor.name.clone()
            };

            if sensor.parameters.is_empty() {
                return vec![(key_of(id, ""), name, None)];
            }

            sensor
                .parameters
                .iter()
                .map(|(parameter_name, parameter)| {
                    let label = if sensor.parameters.len() > 1 {
                        format!("{name} · {}", harmless(parameter_name, LONGEST_PARAMETER))
                    } else {
                        name.clone()
                    };

                    (key_of(id, parameter_name), label, Some(parameter))
                })
                .collect()
        })
        .map(|(key, name, parameter)| {
            let parameter = parameter.unwrap_or(&SILENT);
            let line = parameter.is_a_temperature().then(|| {
                let next = *line.get_or_insert_with(|| Thermal::all(session).len());

                line = Some(next + 1);
                next
            });

            Listed {
                key,
                name,
                parameter,
                line: line.filter(|line| *line < Thermal::LINES),
            }
        })
        .collect()
}

static SILENT: Parameter = Parameter {
    unit: None,
    value: None,
    decimals: 0,
    seen: None,
};

impl SensorReading {
    pub fn all(session: &Session) -> Vec<Self> {
        listed(session)
            .into_iter()
            .map(|listed| {
                let (value, unit) = match listed.unit() {
                    Some(unit) if unit.is_a_temperature() => (
                        listed.parameter.value.map(|told| unit.celsius(told)),
                        Some(Degrees::Celsius.sign().to_owned()),
                    ),
                    Some(Unit::Named(unit)) => (listed.parameter.value, Some(unit.clone())),
                    _ => (listed.parameter.value, None),
                };

                Self {
                    name: listed.name,
                    value,
                    unit,
                }
            })
            .collect()
    }
}

impl SensorRow {
    pub const TITLE: &str = "Other sensors";

    pub const TRACE: Plot = Plot {
        width: 300.0,
        height: 24.0,
        span: Chart::SPAN,
    };

    pub fn all(session: &Session) -> Vec<Self> {
        let sensors = session.sensors();
        let degrees = session.units().degrees;

        listed(session)
            .into_iter()
            .map(|listed| Self::of(sensors, degrees, listed))
            .collect()
    }

    fn of(sensors: &Sensors, degrees: Degrees, listed: Listed<'_>) -> Self {
        let Listed {
            key,
            name,
            parameter,
            line,
        } = listed;
        let shown = |value: f64| shown(parameter, degrees, value);

        let value = parameter.value.map_or_else(|| NO_VALUE.to_owned(), shown);
        let room = parameter
            .seen
            .map(|(lowest, highest)| [lowest, highest].map(|value| shown(value).chars().count()))
            .into_iter()
            .flatten()
            .chain([NO_VALUE.len()])
            .max()
            .unwrap_or_default();
        let trace = (!parameter.is_a_temperature())
            .then(|| trace_of(sensors, &key, &name, &value, &shown))
            .flatten();

        Self {
            key,
            name,
            room,
            line,
            is_silent: parameter.value.is_none(),
            is_old: sensors.is_old(),
            value,
            trace,
        }
    }
}

fn shown(parameter: &Parameter, degrees: Degrees, value: f64) -> String {
    match &parameter.unit {
        Some(unit) if unit.is_a_temperature() => degrees.temperature(Some(unit.celsius(value))),

        Some(Unit::Named(unit)) if !unit.is_empty() => {
            format::with_unit(Some(value), parameter.decimals, unit)
        }

        _ => format::fixed(value, parameter.decimals),
    }
}

fn trace_of(
    sensors: &Sensors,
    key: &str,
    name: &str,
    now: &str,
    shown: &impl Fn(f64) -> String,
) -> Option<SensorTrace> {
    let history = sensors.history();
    let plot = SensorRow::TRACE;
    let seconds = usize::try_from(Duration::as_secs(&plot.span)).unwrap_or(usize::MAX);

    let newest_first: Vec<_> = history
        .readings(key)?
        .rev()
        .take(seconds.saturating_add(1))
        .copied()
        .collect();
    let values = || {
        newest_first
            .iter()
            .filter_map(|reading| reading.temperature)
    };

    let lowest = values().reduce(f64::min)?;
    let highest = values().reduce(f64::max)?;
    let newest = history.newest_at().map_or(0, |newest| newest.as_secs());

    let strokes = chart::strokes_between(plot, newest, &newest_first, lowest, highest);
    let range = if shown(lowest) == shown(highest) {
        shown(lowest)
    } else {
        format!("{} to {}", shown(lowest), shown(highest))
    };

    Some(SensorTrace {
        strokes,
        range,
        words: format!(
            "{name}: {now}, lowest {}, highest {}",
            shown(lowest),
            shown(highest)
        ),
    })
}
