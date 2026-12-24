use toml::{Table, Value};

use super::{Carrier, NO_SUCH_OPTION, Takes, place_of, refusal_of, with};
use crate::import::conf::Options;

const HISTORY_FIELD: &str = "history_field_";
const PARAMETER: &str = "parameter_";
const LINE_BREAK: &str = "\n    ";
const NOT_BUILT: &str = "a sensor of Moonraker's speaks MQTT, which is not built into tillerd yet";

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
    pub(super) fn tell_of_a_sensor(&mut self, section: &str, name: &str, options: &Options) {
        let mut sensor = with_the_parameters_of(options);
        let mut history = Table::new();

        for (option, written) in options {
            let Some(field) = option.strip_prefix(HISTORY_FIELD) else {
                continue;
            };
            let place = place_of(section, option);
            let read = self.read_history_field(&place, written);

            let with_it = with(
                sensor.clone(),
                &["history", field],
                Value::Table(read.clone()),
            );

            match refusal_of(&with(
                Table::new(),
                &["sensor", name],
                Value::Table(with_it.clone()),
            )) {
                None => {
                    sensor = with_it;
                    history.insert(field.to_owned(), Value::Table(read));
                }

                Some(why) => self.leave_out(place, why),
            }
        }

        self.leave_out(format!("[{section}]"), why_with(name, &history));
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

fn with_the_parameters_of(options: &Options) -> Table {
    let named = options
        .iter()
        .filter_map(|(option, written)| Some((option.strip_prefix(PARAMETER)?, written.as_str())));
    let of_the_history = options
        .iter()
        .filter(|(option, _)| option.starts_with(HISTORY_FIELD))
        .flat_map(|(_, written)| pairs_in(written))
        .filter_map(|(key, value)| (key == "parameter").then_some((value, "")));

    let parameters = of_the_history
        .chain(named)
        .map(|(name, written)| {
            let units = pairs_in(written)
                .filter(|(key, _)| *key == "units")
                .map(|(key, value)| (key.to_owned(), Value::String(value.to_owned())));

            (name.to_owned(), Value::Table(units.collect()))
        })
        .collect();

    Table::from_iter([
        ("type".to_owned(), Value::String("http".to_owned())),
        (
            "url".to_owned(),
            Value::String("http://127.0.0.1/".to_owned()),
        ),
        ("parameters".to_owned(), Value::Table(parameters)),
    ])
}

fn pairs_in(written: &str) -> impl Iterator<Item = (&str, &str)> {
    written
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .filter(|(_, value)| !value.is_empty())
}

fn why_with(name: &str, history: &Table) -> String {
    if history.is_empty() {
        return NOT_BUILT.to_owned();
    }

    let fields = history
        .iter()
        .map(|(field, options)| format!("history.{field} = {options}"))
        .collect::<Vec<_>>()
        .join(LINE_BREAK);

    let is_bare = name
        .chars()
        .all(|sign| sign.is_ascii_alphanumeric() || "_-".contains(sign));
    let key = if is_bare {
        name.to_owned()
    } else {
        Value::String(name.to_owned()).to_string()
    };

    format!(
        "{NOT_BUILT}. If its device answers over HTTP, read it as [sensor.{key}] (docs/sensors.md) \
         and the history keeps the same of it with{LINE_BREAK}{fields}"
    )
}
