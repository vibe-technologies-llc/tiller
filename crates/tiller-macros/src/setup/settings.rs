use std::collections::BTreeMap;

use tiller_config::{PurgeSection, PurgeStyle};

use crate::{
    klipper_config::{lines_of, without_comment},
    literal::Literal,
};

const STYLE: &str = "style";
const TOUCH_BEFORE_MESH: &str = "touch_before_mesh";
const LINE: &str = "line";
const BLOB: &str = "blob";
const PARK_PLACES: [&str; 7] = [
    "back",
    "back_left",
    "back_right",
    "front",
    "front_left",
    "front_right",
    "custom",
];
const PAUSE_NUMBERS: [(&str, f64, f64); 7] = [
    ("park_x", -2000.0, 2000.0),
    ("park_y", -2000.0, 2000.0),
    ("lift_mm", 0.0, 500.0),
    ("retract_mm", 0.0, 20.0),
    ("travel_mm_per_s", 1.0, 1000.0),
    ("lift_mm_per_s", 1.0, 200.0),
    ("retract_mm_per_s", 1.0, 200.0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    Number { least: f64, most: f64 },
    OneOf(&'static [&'static str]),
    Flag,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub variable: &'static str,
    pub takes: Takes,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Word(&'static str),
    Flag(bool),
}

pub type Values = BTreeMap<&'static str, Value>;

impl Setting {
    pub fn read(&self, text: &str) -> Option<Value> {
        let text = text.trim();

        match self.takes {
            Takes::Number { least, most } => text
                .parse()
                .ok()
                .filter(|number| (least..=most).contains(number))
                .map(Value::Number),

            Takes::OneOf(words) => {
                let named = text.trim_matches(['\'', '"']);

                words
                    .iter()
                    .find(|word| word.eq_ignore_ascii_case(named))
                    .map(|word| Value::Word(word))
            }

            Takes::Flag => match text {
                "True" | "true" | "1" => Some(Value::Flag(true)),
                "False" | "false" | "0" => Some(Value::Flag(false)),
                _ => None,
            },
        }
    }
}

impl Value {
    pub fn literal(self) -> Option<String> {
        let literal = match self {
            Self::Number(number) => Literal::number(number)?,
            Self::Word(word) => Literal::text(word),
            Self::Flag(flag) => Literal::flag(flag),
        };

        Some(literal.to_string())
    }
}

pub fn purge_settings() -> Vec<Setting> {
    let numbers = PurgeSection::default().numbers().map(|number| Setting {
        variable: number.key,
        takes: Takes::Number {
            least: number.least,
            most: number.most,
        },
    });

    let style = Setting {
        variable: STYLE,
        takes: Takes::OneOf(&[LINE, BLOB]),
    };
    let touch_before_mesh = Setting {
        variable: TOUCH_BEFORE_MESH,
        takes: Takes::Flag,
    };

    [style, touch_before_mesh]
        .into_iter()
        .chain(numbers)
        .collect()
}

pub fn pause_settings() -> Vec<Setting> {
    let place = Setting {
        variable: "park_place",
        takes: Takes::OneOf(&PARK_PLACES),
    };

    let numbers = PAUSE_NUMBERS.map(|(variable, least, most)| Setting {
        variable,
        takes: Takes::Number { least, most },
    });

    [place].into_iter().chain(numbers).collect()
}

pub fn blob() -> (&'static str, Value) {
    (STYLE, Value::Word(BLOB))
}

pub fn purge_as_installed(
    configured: &PurgeSection,
    is_set: impl Fn(&str) -> bool,
    in_the_copy: impl Fn(&str) -> Option<String>,
) -> PurgeSection {
    let usual = PurgeSection::default();
    let mut section = configured.clone();

    let is_changed = |key: &str| {
        let numbers = configured.numbers().into_iter().zip(usual.numbers());

        numbers
            .into_iter()
            .any(|(number, usual)| number.key == key && number != usual)
            || (key == STYLE && configured.style != usual.style)
            || (key == TOUCH_BEFORE_MESH && configured.touch_before_mesh != usual.touch_before_mesh)
    };

    for setting in purge_settings() {
        let key = setting.variable;

        if is_set(key) || is_changed(key) {
            continue;
        }

        match in_the_copy(key).and_then(|text| setting.read(&text)) {
            Some(Value::Number(number)) => section.set_number(key, number),
            Some(Value::Word(BLOB)) => section.style = PurgeStyle::Blob,
            Some(Value::Word(_)) => section.style = PurgeStyle::Line,
            Some(Value::Flag(flag)) => section.touch_before_mesh = flag,
            None => {}
        }
    }

    section
}

pub fn variable_on(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.strip_prefix("variable_")?.split_once([':', '='])?;

    Some((name.trim_end(), value))
}

pub fn with_values(contents: &str, settings: &[Setting], values: &Values) -> String {
    let mut written = String::with_capacity(contents.len());

    for line in lines_of(contents) {
        let replaced = replaced(line.text, settings, values);

        written.push_str(replaced.as_deref().unwrap_or(line.text));
        written.push_str(&contents[line.start + line.text.len()..line.end]);
    }

    written
}

fn replaced(line: &str, settings: &[Setting], values: &Values) -> Option<String> {
    let spoken = without_comment(line).trim_end();
    let (variable, before) = variable_on(spoken)?;

    let setting = settings
        .iter()
        .find(|setting| setting.variable == variable)?;
    let value = *values.get(variable)?;

    if setting.read(before) == Some(value) {
        return None;
    }

    let comment = &line[spoken.len()..];

    Some(format!(
        "variable_{variable}: {}{comment}",
        value.literal()?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_installed_copy_says_counts_where_the_configuration_is_silent() {
        let configured = PurgeSection {
            margin_mm: 7.0,
            ..PurgeSection::default()
        };
        let copy = |key: &str| {
            let text = match key {
                "style" => "'Blob'",
                "length_mm" => "45",
                "margin_mm" => "20",
                "height_mm" => "0.5",
                "retract_mm" => "99",
                "touch_before_mesh" => "True",
                _ => return None,
            };

            Some(text.to_owned())
        };

        assert_eq!(
            purge_as_installed(&configured, |key| key == "height_mm", copy),
            PurgeSection {
                style: PurgeStyle::Blob,
                length_mm: 45.0,
                margin_mm: 7.0,
                touch_before_mesh: true,
                ..PurgeSection::default()
            }
        );
    }

    #[test]
    fn a_value_is_changed_in_its_line_and_what_stands_behind_it_stays() {
        let contents = "[m]\r\nvariable_length_mm: 30.0  # mine\r\nvariable_style: 'line'\r\n\
                        variable_other: 1\r\nvariable_flow_mm3_per_s: 12.0";
        let values = Values::from([
            ("length_mm", Value::Number(40.0)),
            ("flow_mm3_per_s", Value::Number(12.0)),
            blob(),
        ]);

        assert_eq!(
            with_values(contents, &purge_settings(), &values),
            contents.replace("30.0", "40.0").replace("'line'", "'blob'")
        );
    }
}
