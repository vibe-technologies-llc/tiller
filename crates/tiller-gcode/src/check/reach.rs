use std::collections::BTreeMap;

use super::{given::Given, printer::Printer};
use crate::language::{
    Family, LineState, Reference,
    syntax::{Form, Line},
};

const DEEPEST_NESTING: usize = 16;

const DO_ANYTHING: [&str; 12] = [
    "CANCEL_PRINT",
    "CARTOGRAPHER_TEMPERATURE_CALIBRATE",
    "FIRMWARE_RESTART",
    "M24",
    "M25",
    "PAUSE",
    "RESTART",
    "RESUME",
    "SAVE_CONFIG",
    "SDCARD_PRINT_FILE",
    "TUNING_TOWER",
    "UPDATE_DELAYED_GCODE",
];

const STAND_STILL: [&str; 26] = [
    "BED_MESH_CLEAR",
    "BED_MESH_MAP",
    "BED_MESH_OFFSET",
    "BED_MESH_OUTPUT",
    "BED_MESH_PROFILE",
    "G17",
    "G18",
    "G19",
    "G21",
    "G4",
    "GET_CURRENT_SKEW",
    "GET_POSITION",
    "GET_RETRACTION",
    "M114",
    "M204",
    "M400",
    "SAVE_GCODE_STATE",
    "SET_EXTRUDER_ROTATION_DISTANCE",
    "SET_INPUT_SHAPER",
    "SET_PRESSURE_ADVANCE",
    "SET_RETRACTION",
    "SET_SERVO",
    "SET_SKEW",
    "SET_VELOCITY_LIMIT",
    "SKEW_PROFILE",
    "SYNC_EXTRUDER_MOTION",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    pub heat: bool,
    pub motion: bool,
}

impl Reach {
    pub const NOTHING: Self = Self {
        heat: false,
        motion: false,
    };
    pub const EVERYTHING: Self = Self {
        heat: true,
        motion: true,
    };

    fn and(self, other: Self) -> Self {
        Self {
            heat: self.heat || other.heat,
            motion: self.motion || other.motion,
        }
    }

    pub fn of_klippers(name: &str, family: Family) -> Self {
        if DO_ANYTHING.contains(&name) {
            return Self::EVERYTHING;
        }

        if STAND_STILL.contains(&name) {
            return Self::NOTHING;
        }

        Self {
            heat: matches!(family, Family::Heating),
            motion: matches!(family, Family::Movement | Family::Extrusion),
        }
    }
}

pub fn of_every_macro(printer: &Printer, reference: &Reference) -> BTreeMap<String, Reach> {
    let mut found = BTreeMap::new();

    for name in printer.macros.keys() {
        of_a_name(name, printer, reference, &mut found, 0);
    }

    found
}

fn of_a_name(
    name: &str,
    printer: &Printer,
    reference: &Reference,
    found: &mut BTreeMap<String, Reach>,
    depth: usize,
) -> Reach {
    if let Some(known) = found.get(name) {
        return *known;
    }

    if depth > DEEPEST_NESTING {
        return Reach::EVERYTHING;
    }

    if let Some(gcode) = printer.macros.get(name) {
        found.insert(name.to_owned(), Reach::EVERYTHING);

        let reach = gcode.as_deref().map_or(Reach::EVERYTHING, |gcode| {
            of_a_macro(gcode, printer, reference, found, depth + 1)
        });

        found.insert(name.to_owned(), reach);

        return reach;
    }

    of_klippers_own(name, printer, reference)
}

fn of_klippers_own(name: &str, printer: &Printer, reference: &Reference) -> Reach {
    let original = printer.renamed.get(name).map_or(name, String::as_str);

    match reference.known(original) {
        Some(known) if known.is_taken_by_klipper() => Reach::of_klippers(known.name, known.family),

        Some(_) if !printer.may_know(name) => Reach::NOTHING,
        _ => Reach::EVERYTHING,
    }
}

fn of_a_macro(
    gcode: &str,
    printer: &Printer,
    reference: &Reference,
    found: &mut BTreeMap<String, Reach>,
    depth: usize,
) -> Reach {
    let mut state = LineState::MACRO;
    let mut reach = Reach::NOTHING;

    for line in gcode.lines() {
        let read = Line::read(line.as_bytes(), state);

        state = read.after;

        for statement in &read.statements {
            let of_the_statement = match statement.form {
                Form::Nothing => Reach::NOTHING,
                Form::Templated | Form::Unreadable => Reach::EVERYTHING,

                Form::Lettered | Form::Spelled | Form::WithText => {
                    let given = Given::of(line.as_bytes(), &read, statement);

                    of_a_name(&given.name, printer, reference, found, depth)
                }
            };

            reach = reach.and(of_the_statement);
        }
    }

    reach
}
