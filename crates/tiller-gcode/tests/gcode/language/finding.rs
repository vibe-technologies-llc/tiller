use std::sync::LazyLock;

use proptest::prelude::*;
use tiller_gcode::language::{OwnInstruction, Reference};

use super::{REFERENCE, lines::text};

const ASKED: [(&str, &str); 75] = [
    ("wait for bed", "M190"),
    ("wait for the bed to heat up", "M190"),
    ("heat the bed and wait", "M190"),
    ("turn off motors", "M84"),
    ("disable steppers", "M84"),
    ("fan half", "M106"),
    ("turn on fan", "M106"),
    ("fan off", "M107"),
    ("home", "G28"),
    ("home all axes", "G28"),
    ("hoem", "G28"),
    ("pressure advance", "SET_PRESSURE_ADVANCE"),
    ("presure advanse", "SET_PRESSURE_ADVANCE"),
    ("linear advance", "SET_PRESSURE_ADVANCE"),
    ("retract", "G10"),
    ("retraction length", "SET_RETRACTION"),
    ("M190", "M190"),
    ("g28", "G28"),
    ("G1", "G1"),
    ("heat nozzle", "M104"),
    ("hotend temperature", "M104"),
    ("extruder temperature", "M104"),
    ("wait for nozzle", "M109"),
    ("wait for hotend", "M109"),
    ("heat the plate", "M140"),
    ("bed temperature", "M140"),
    ("emergency stop", "M112"),
    ("halt", "M112"),
    ("kill", "M112"),
    ("stop print", "CANCEL_PRINT"),
    ("cancel print", "CANCEL_PRINT"),
    ("pause", "PAUSE"),
    ("resume print", "RESUME"),
    ("continue", "RESUME"),
    ("bed mesh", "BED_MESH_CALIBRATE"),
    ("level the bed", "BED_MESH_CALIBRATE"),
    ("auto bed leveling", "BED_MESH_CALIBRATE"),
    ("z offset", "SET_GCODE_OFFSET"),
    ("baby stepping", "SET_GCODE_OFFSET"),
    ("print speed", "M220"),
    ("feedrate", "M220"),
    ("acceleration", "SET_VELOCITY_LIMIT"),
    ("flow", "M221"),
    ("extrusion multiplier", "M221"),
    ("relative extrusion", "M83"),
    ("absolute positioning", "G90"),
    ("reset extruder", "G92"),
    ("show message", "M117"),
    ("restart", "RESTART"),
    ("restart firmware", "FIRMWARE_RESTART"),
    ("save settings", "SAVE_CONFIG"),
    ("eeprom", "SAVE_CONFIG"),
    ("pid tuning", "PID_CALIBRATE"),
    ("input shaper", "SET_INPUT_SHAPER"),
    ("ringing", "SHAPER_CALIBRATE"),
    ("change filament", "M600"),
    ("led colour", "SET_LED"),
    ("light", "SET_LED"),
    ("turn off heaters", "TURN_OFF_HEATERS"),
    ("cool down", "TURN_OFF_HEATERS"),
    ("wait", "G4"),
    ("sleep", "G4"),
    ("arc", "G2"),
    ("draw a circle", "G2"),
    ("move", "G1"),
    ("skip object", "EXCLUDE_OBJECT"),
    ("motor current", "SET_TMC_CURRENT"),
    ("esteps", "SET_EXTRUDER_ROTATION_DISTANCE"),
    ("temperature tower", "TUNING_TOWER"),
    ("tool change", "T"),
    ("where is the head", "GET_POSITION"),
    ("wait until moves are done", "M400"),
    ("idle timeout", "SET_IDLE_TIMEOUT"),
    ("quad gantry level", "QUAD_GANTRY_LEVEL"),
    ("set fan speed", "SET_FAN_SPEED"),
];

static BUILT_AGAIN: LazyLock<Reference> = LazyLock::new(Reference::default);

const FIRST_OF_TEN: usize = 8;

fn names(reference: &Reference, asked: &str, at_most: usize) -> Vec<String> {
    reference
        .find(asked, at_most)
        .iter()
        .map(|entry| entry.name().to_owned())
        .collect()
}

#[test]
fn what_people_type_finds_what_they_mean() {
    let mut missed = Vec::new();
    let mut later = Vec::new();

    for (asked, wanted) in ASKED {
        let found = names(&REFERENCE, asked, 3);

        match found.iter().position(|name| name == wanted) {
            Some(0) => {}
            Some(_) => later.push(asked),
            None => missed.push((asked, found)),
        }
    }

    assert!(missed.is_empty(), "{missed:#?}");
    assert!(
        (ASKED.len() - later.len()) * 10 >= ASKED.len() * FIRST_OF_TEN,
        "{later:#?}"
    );
}

#[test]
fn the_words_the_owner_named_find_their_instruction_first() {
    let firsts = [
        ("wait for bed", ["M190"].as_slice()),
        ("turn off motors", &["M18", "M84"]),
        ("fan half", &["M106"]),
        ("home", &["G28"]),
        ("M190", &["M190"]),
    ];

    for (asked, wanted) in firsts {
        let first = names(&REFERENCE, asked, 1).remove(0);

        assert!(wanted.contains(&first.as_str()), "{asked}: {first}");
    }
}

#[test]
fn every_instruction_is_found_first_by_its_own_name() {
    for known in REFERENCE.instructions() {
        assert_eq!(names(&REFERENCE, known.name, 1), [known.name]);
    }
}

#[test]
fn macros_of_the_printer_are_found_by_name_and_by_help() {
    let reference = Reference::new([
        OwnInstruction::new("SCRUB_NOZZLE", Some("Brushes ooze off".to_owned())),
        OwnInstruction::new("PRINT_START", None),
    ]);

    assert_eq!(names(&reference, "scrub", 1), ["SCRUB_NOZZLE"]);
    assert_eq!(names(&reference, "brush", 1), ["SCRUB_NOZZLE"]);
    assert!(names(&reference, "start print", 3).contains(&"PRINT_START".to_owned()));
}

#[test]
fn nothing_is_found_for_nothing() {
    for asked in ["", "   ", ";;;", "xqzwv"] {
        assert_eq!(names(&REFERENCE, asked, 5), [""; 0], "{asked:?}");
    }
}

#[test]
fn a_doubled_letter_of_any_alphabet_is_taken_off_whole() {
    assert_eq!(names(&REFERENCE, "aaééing", 5), [""; 0]);
    assert_eq!(
        names(&REFERENCE, "stopping", 1),
        names(&REFERENCE, "stop", 1)
    );
}

proptest! {
    #[test]
    fn any_words_find_the_same_every_time_and_no_more_than_asked_for(
        asked in text("\\PC{0,60}"),
        at_most in 0usize..8,
    ) {
        let one = names(&REFERENCE, &asked, at_most);
        let other = names(&BUILT_AGAIN, &asked, at_most);

        prop_assert!(one.len() <= at_most);
        prop_assert_eq!(one, other);
    }
}
