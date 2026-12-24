use toml::{Table, Value};

use super::{
    Carrier, NO_SUCH_OPTION, NOTHING_WITHOUT_IT, Takes, known, place_of,
    templates::{Measurement, measurements_in},
};
use crate::import::conf::Options;

const HISTORY_FIELD: &str = "history_field_";
const PARAMETER: &str = "parameter_";
const TEMPLATE: &str = "state_response_template";
const OVER_MQTT: &str = "mqtt";
const TEMPLATE_NOT_READ: &str = "tillerd does not run its template: name the place of each number \
                                 under [sensor.<name>.parameters] as `path` (docs/sensors.md)";
const MEASUREMENT_NOT_READ: &str = "tillerd does not run its template: name the place of the \
                                    number as `path`, and what it is multiplied by as `scale` \
                                    (docs/sensors.md)";

const OPTIONS_OF_A_HISTORY_FIELD: [(&str, &str, Takes); 9] = [
    ("parameter", "parameter", Takes::Text),
    ("desc", "description", Takes::Text),
    ("strategy", "strategy", Takes::Text),
    ("units", "units", Takes::Text),
    ("init_tracker", "init_tracker", Takes::Truth),
    ("exclude_paused", "exclude_paused", Takes::Truth),
    ("report_total", "report_total", Takes::Truth),
    ("report_maximum", "report_maximum", Takes::Truth),
    ("precision", "precision", Takes::Number),
];

impl Carrier {
    pub(super) fn take_sensor(&mut self, section: &str, name: &str, options: &Options) {
        let whole = format!("[{section}]");
        let kind = options.get("type").map(|kind| kind.trim().to_lowercase());

        if kind.as_deref() != Some(OVER_MQTT) {
            self.leave_out(
                whole,
                "Moonraker itself knows only sensors of the type mqtt",
            );
            return;
        }

        let of_a_parameter = |option: &str| {
            option.starts_with(PARAMETER) || option.starts_with(HISTORY_FIELD) || option == TEMPLATE
        };
        let plain = options
            .iter()
            .filter(|(option, _)| !of_a_parameter(option))
            .map(|(option, value)| (option.clone(), value.clone()))
            .chain([("type".to_owned(), OVER_MQTT.to_owned())])
            .collect::<Options>();

        let measurements = options
            .get(TEMPLATE)
            .and_then(|template| measurements_in(template));

        let Some(measurements) = measurements else {
            self.leave_out(place_of(section, TEMPLATE), TEMPLATE_NOT_READ);
            self.leave_out(whole, NOTHING_WITHOUT_IT);
            return;
        };

        let parameters = self.read_parameters(section, options, measurements);

        if parameters.is_empty() {
            self.leave_out(whole, NOTHING_WITHOUT_IT);
            return;
        }

        let Some(mut sensor) = self.read_whole_section(section, &plain, known::option_of_a_sensor)
        else {
            return;
        };

        sensor.insert("parameters".to_owned(), Value::Table(parameters));

        if self.keep(&whole, &["sensor", name], Value::Table(sensor)) {
            self.take_history_of_a_sensor(section, name, options);
        }
    }

    fn read_parameters(
        &mut self,
        section: &str,
        options: &Options,
        measurements: Vec<Measurement>,
    ) -> Table {
        let mut parameters = Table::new();

        for Measurement { parameter, reading } in measurements {
            let Some(reading) = reading else {
                self.leave_out(
                    format!("{}, {parameter}", place_of(section, TEMPLATE)),
                    MEASUREMENT_NOT_READ,
                );
                continue;
            };

            let mut written = Table::new();

            if let Some(path) = reading.path {
                written.insert("path".to_owned(), Value::String(path));
            }

            if (reading.scale - 1.0).abs() > f64::EPSILON {
                written.insert("scale".to_owned(), Value::Float(reading.scale));
            }

            parameters.insert(parameter, Value::Table(written));
        }

        for (option, written) in options {
            let Some(name) = option.strip_prefix(PARAMETER) else {
                continue;
            };
            let place = place_of(section, option);

            let Some(Value::Table(parameter)) = parameters.get_mut(name) else {
                self.leave_out(
                    place,
                    "the template gives it no value that tillerd can read",
                );
                continue;
            };

            for (key, value) in pairs_in(written) {
                if key == "units" {
                    parameter.insert(key.to_owned(), Value::String(value.to_owned()));
                } else {
                    self.leave_out(format!("{place}, {key}"), NO_SUCH_OPTION);
                }
            }
        }

        parameters
    }

    fn take_history_of_a_sensor(&mut self, section: &str, name: &str, options: &Options) {
        for (option, written) in options {
            let Some(field) = option.strip_prefix(HISTORY_FIELD) else {
                continue;
            };
            let place = place_of(section, option);
            let read = self.read_history_field(&place, written);

            self.keep(
                &place,
                &["sensor", name, "history", field],
                Value::Table(read),
            );
        }
    }

    fn read_history_field(&mut self, place: &str, written: &str) -> Table {
        let mut field = Table::new();

        for (key, value) in pairs_in(written) {
            let ours = OPTIONS_OF_A_HISTORY_FIELD
                .iter()
                .find(|(theirs, ..)| *theirs == key);
            let read = match ours {
                Some((_, ours, takes)) => {
                    let value = if key == "strategy" {
                        value.to_lowercase()
                    } else {
                        value.to_owned()
                    };

                    takes.read(&value).map(|value| (*ours, value))
                }

                None => Err(NO_SUCH_OPTION),
            };

            match read {
                Ok((ours, value)) => drop(field.insert(ours.to_owned(), value)),
                Err(why) => self.leave_out(format!("{place}, {key}"), why),
            }
        }

        field
    }
}

fn pairs_in(written: &str) -> impl Iterator<Item = (&str, &str)> {
    written
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .filter(|(_, value)| !value.is_empty())
}
