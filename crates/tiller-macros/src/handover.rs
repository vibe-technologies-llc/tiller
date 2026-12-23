use tiller_config::{PurgeSection, PurgeStyle};

use crate::literal::Literal;

pub const PURGE_OBJECT: &str = "gcode_macro TILLER_PURGE";

const FILE: &str = "bounds_file";
const FILE_SIZE: &str = "bounds_file_size";
const MINIMUM: &str = "bounds_minimum";
const MAXIMUM: &str = "bounds_maximum";

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredFile {
    pub name: String,
    pub size: u64,
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

pub fn handover(
    settings: &PurgeSection,
    measured: Option<&MeasuredFile>,
    has_variable: impl Fn(&str) -> bool,
) -> String {
    let bounds = measured
        .and_then(in_the_order_written)
        .filter(|bounds| bounds.iter().all(|(variable, _)| has_variable(variable)));

    let lines: Vec<String> = [(FILE, Literal::text(""))]
        .into_iter()
        .chain(settings_of(settings))
        .filter(|(variable, _)| has_variable(variable))
        .chain(bounds.into_iter().flatten())
        .map(|(variable, literal)| {
            format!("SET_GCODE_VARIABLE MACRO=TILLER_PURGE VARIABLE={variable} VALUE=\"{literal}\"")
        })
        .collect();

    lines.join("\n")
}

fn settings_of(settings: &PurgeSection) -> impl Iterator<Item = (&'static str, Literal)> {
    let style = match settings.style {
        PurgeStyle::Line => "line",
        PurgeStyle::Blob => "blob",
    };
    let numbers = settings
        .numbers()
        .into_iter()
        .filter_map(|number| Some((number.key, Literal::number(number.value)?)));

    [("style", Literal::text(style))].into_iter().chain(numbers)
}

fn in_the_order_written(measured: &MeasuredFile) -> Option<[(&'static str, Literal); 4]> {
    Some([
        (MINIMUM, Literal::point(measured.minimum)?),
        (MAXIMUM, Literal::point(measured.maximum)?),
        (FILE_SIZE, Literal::whole(measured.size)),
        (FILE, Literal::text(&measured.name)),
    ])
}
