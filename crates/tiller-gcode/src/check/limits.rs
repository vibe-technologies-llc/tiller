use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

const COLDEST_TO_EXTRUDE: f64 = 170.0;
const LONGEST_WITHOUT_PRINTING: f64 = 50.0;
const FILAMENT_DIAMETER: f64 = 1.75;
const NOZZLES_IN_THE_LARGEST_LINE: f64 = 4.0;
const PIECE_OF_AN_ARC: f64 = 1.0;

const BED: &str = "heater_bed";
const EXTRUDER: &str = "extruder";
const GENERIC_HEATER: &str = "heater_generic";
const DRIVER: &str = "tmc";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ExtruderLimits {
    pub coldest: f64,
    pub longest_without_printing: f64,
    pub largest_line: f64,
    pub nozzle: Option<f64>,
    pub filament_area: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct HeaterLimits {
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
    pub extruder: Option<ExtruderLimits>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Ends {
    pub lowest: Option<f64>,
    pub highest: Option<f64>,
}

impl Ends {
    fn of(section: &Map<String, Value>) -> Self {
        Self {
            lowest: Some(number(section, "position_min").unwrap_or_default()),
            highest: number(section, "position_max"),
        }
    }

    fn or_farther(self, other: Self) -> Self {
        Self {
            lowest: self
                .lowest
                .zip(other.lowest)
                .map(|(one, other)| one.min(other)),
            highest: self
                .highest
                .zip(other.highest)
                .map(|(one, other)| one.max(other)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Area {
    Rectangle([Ends; 2]),
    Circle(f64),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum HomingOfZ {
    Upwards,
    Down { at: Option<[f64; 2]> },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Limits {
    pub heaters: BTreeMap<String, HeaterLimits>,
    pub area: Area,
    pub height: Ends,
    pub homing_of_z: HomingOfZ,
    pub speed: Option<f64>,
    pub acceleration: Option<f64>,
    pub idle_timeout: Option<f64>,
    pub currents: BTreeMap<String, f64>,
    pub piece_of_an_arc: f64,
    pub can_force_moves: bool,
    sections: BTreeSet<String>,
}

impl Limits {
    pub fn from_settings(settings: &Value) -> Option<Self> {
        let settings = settings
            .as_object()
            .filter(|settings| !settings.is_empty())?;
        let section = |name: &str| settings.get(name).and_then(Value::as_object);
        let number_in = |name: &str, option: &str| number(section(name)?, option);

        let heaters = settings
            .iter()
            .filter_map(|(name, section)| {
                let heater = heater_called(name)?;

                Some((heater.to_owned(), read_heater(heater, section.as_object()?)))
            })
            .collect();

        let currents = settings
            .iter()
            .filter(|(name, _)| name.starts_with(DRIVER))
            .filter_map(|(name, section)| {
                let (_, stepper) = name.split_once(' ')?;
                let current = number(section.as_object()?, "run_current")?;

                Some((stepper.trim().to_owned(), current))
            })
            .collect();

        let kinematics = section("printer")
            .and_then(|printer| printer.get("kinematics"))
            .and_then(Value::as_str)
            .unwrap_or_default();

        let second = section("dual_carriage");

        let ends_of = |axis: &str| {
            let ends = section(&format!("stepper_{axis}"))
                .or_else(|| section(&format!("carriage {axis}")))
                .map_or(Ends::default(), Ends::of);

            second
                .filter(|second| second.get("axis").and_then(Value::as_str) == Some(axis))
                .map_or(ends, |second| ends.or_farther(Ends::of(second)))
        };

        let is_a_delta = matches!(kinematics, "delta" | "rotary_delta");

        let area = match kinematics {
            "delta" | "rotary_delta" => number_in("printer", "print_radius")
                .or_else(|| number_in("printer", "delta_radius"))
                .map_or(Area::Unknown, Area::Circle),
            "polar" => number_in("stepper_arm", "position_max").map_or(Area::Unknown, Area::Circle),
            "cartesian" | "corexy" | "corexz" | "hybrid_corexy" | "hybrid_corexz"
            | "generic_cartesian" => Area::Rectangle([ends_of("x"), ends_of("y")]),
            _ => Area::Unknown,
        };

        let height = match area {
            Area::Circle(_) if is_a_delta => Ends {
                lowest: Some(number_in("printer", "minimum_z_position").unwrap_or_default()),
                highest: number_in("stepper_a", "position_endstop"),
            },
            Area::Unknown => Ends::default(),
            _ => ends_of("z"),
        };

        let homes_up = section("stepper_z")
            .or_else(|| section("carriage z"))
            .and_then(|section| section.get("homing_positive_dir"))
            .and_then(is_true);

        let homing_of_z = if is_a_delta || homes_up == Some(true) {
            HomingOfZ::Upwards
        } else if section("homing_override").is_some() || homes_up.is_none() {
            HomingOfZ::Unknown
        } else {
            HomingOfZ::Down {
                at: section("safe_z_home").and_then(|section| place(section, "home_xy_position")),
            }
        };

        Some(Self {
            heaters,
            area,
            height,
            homing_of_z,
            speed: number_in("printer", "max_velocity"),
            acceleration: number_in("printer", "max_accel"),
            idle_timeout: number_in("idle_timeout", "timeout"),
            currents,
            piece_of_an_arc: number_in("gcode_arcs", "resolution").unwrap_or(PIECE_OF_AN_ARC),
            can_force_moves: section("force_move")
                .and_then(|section| section.get("enable_force_move"))
                .and_then(is_true)
                .unwrap_or_default(),
            sections: settings.keys().map(|name| name.to_lowercase()).collect(),
        })
    }

    pub fn has_section(&self, name: &str) -> bool {
        self.sections.contains(name)
    }

    pub fn heater(&self, name: &str) -> Option<&HeaterLimits> {
        self.heaters.get(name).or_else(|| {
            self.heaters
                .iter()
                .find(|(known, _)| known.eq_ignore_ascii_case(name))
                .map(|(_, heater)| heater)
        })
    }
}

fn heater_called(section: &str) -> Option<&str> {
    if section == BED || is_extruder(section) {
        return Some(section);
    }

    section
        .strip_prefix(GENERIC_HEATER)
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

pub fn is_extruder(name: &str) -> bool {
    name.strip_prefix(EXTRUDER)
        .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn read_heater(name: &str, section: &Map<String, Value>) -> HeaterLimits {
    HeaterLimits {
        lowest: number(section, "min_temp"),
        highest: number(section, "max_temp"),
        extruder: is_extruder(name).then(|| read_extruder(section)),
    }
}

fn read_extruder(section: &Map<String, Value>) -> ExtruderLimits {
    let nozzle = number(section, "nozzle_diameter");
    let filament = number(section, "filament_diameter").unwrap_or(FILAMENT_DIAMETER);

    ExtruderLimits {
        coldest: number(section, "min_extrude_temp").unwrap_or(COLDEST_TO_EXTRUDE),
        longest_without_printing: number(section, "max_extrude_only_distance")
            .unwrap_or(LONGEST_WITHOUT_PRINTING),
        largest_line: number(section, "max_extrude_cross_section").unwrap_or_else(|| {
            nozzle.map_or(f64::INFINITY, |nozzle| {
                NOZZLES_IN_THE_LARGEST_LINE * nozzle * nozzle
            })
        }),
        nozzle,
        filament_area: area_of_filament(filament),
    }
}

pub fn area_of_filament(diameter: f64) -> f64 {
    std::f64::consts::PI * (diameter / 2.0).powi(2)
}

pub const COMMON_FILAMENT: f64 = FILAMENT_DIAMETER;

fn number(section: &Map<String, Value>, option: &str) -> Option<f64> {
    let value = section.get(option)?;

    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .filter(|number| number.is_finite())
}

fn is_true(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(value) => Some(*value),
        Value::String(value) => match value.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Some(true),
            "false" | "no" | "off" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn place(section: &Map<String, Value>, option: &str) -> Option<[f64; 2]> {
    let numbers: Vec<f64> = match section.get(option)? {
        Value::Array(numbers) => numbers.iter().filter_map(Value::as_f64).collect(),
        Value::String(text) => text
            .split(',')
            .filter_map(|number| number.trim().parse().ok())
            .collect(),
        _ => return None,
    };

    numbers.try_into().ok()
}
