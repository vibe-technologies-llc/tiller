use tiller_config::{PurgeSection, PurgeStyle};

use crate::literal::Literal;

pub const PURGE_OBJECT: &str = "gcode_macro TILLER_PURGE";

const FILE: &str = "bounds_file";
const FILE_SIZE: &str = "bounds_file_size";
const MINIMUM: &str = "bounds_minimum";
const MAXIMUM: &str = "bounds_maximum";
const MINIMUM_WITHOUT_TOWER: &str = "bounds_minimum_without_tower";
const MAXIMUM_WITHOUT_TOWER: &str = "bounds_maximum_without_tower";
const UNKNOWN_TO_OLDER_COPIES: [&str; 2] = [MINIMUM_WITHOUT_TOWER, MAXIMUM_WITHOUT_TOWER];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
}

impl Area {
    fn corners(self) -> Option<[Literal; 2]> {
        Some([Literal::point(self.minimum)?, Literal::point(self.maximum)?])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasuredFile {
    pub name: String,
    pub size: u64,
    pub bounds: Area,
    pub bounds_without_tower: Option<Area>,
}

pub fn handover(
    settings: &PurgeSection,
    measured: Option<&MeasuredFile>,
    has_variable: impl Fn(&str) -> bool,
) -> String {
    let can_do_without = |variable: &str| UNKNOWN_TO_OLDER_COPIES.contains(&variable);
    let bounds = measured.and_then(in_the_order_written).filter(|bounds| {
        bounds
            .iter()
            .all(|(variable, _)| has_variable(variable) || can_do_without(variable))
    });

    let lines: Vec<String> = [(FILE, Literal::text(""))]
        .into_iter()
        .chain(settings_of(settings))
        .chain(bounds.into_iter().flatten())
        .filter(|(variable, _)| has_variable(variable))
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

    [
        ("style", Literal::text(style)),
        (
            "touch_before_mesh",
            Literal::flag(settings.touch_before_mesh),
        ),
    ]
    .into_iter()
    .chain(numbers)
}

fn in_the_order_written(measured: &MeasuredFile) -> Option<[(&'static str, Literal); 6]> {
    let [minimum, maximum] = measured.bounds.corners()?;
    let [minimum_without_tower, maximum_without_tower] =
        measured.bounds_without_tower.map_or_else(
            || Some([Literal::no_point(), Literal::no_point()]),
            Area::corners,
        )?;

    Some([
        (MINIMUM, minimum),
        (MAXIMUM, maximum),
        (MINIMUM_WITHOUT_TOWER, minimum_without_tower),
        (MAXIMUM_WITHOUT_TOWER, maximum_without_tower),
        (FILE_SIZE, Literal::whole(measured.size)),
        (FILE, Literal::text(&measured.name)),
    ])
}
