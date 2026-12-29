use tiller_gcode::check::{Check, Printer};

use super::shared::{
    all_told, assert_cases, assert_nothing_found, case, check, check_on, printer, settings, with,
};

#[test]
fn what_klipper_does_not_know_is_found_and_what_it_knows_is_not() {
    let cases = [
        case(
            Check::Instructions,
            "SET_PRESURE_ADVANCE ADVANCE=0.05\n",
            "1 look? x1 SET_PRESURE_ADVANCE is not known",
            "SET_PRESSURE_ADVANCE ADVANCE=0.05\n",
        ),
        case(
            Check::Instructions,
            "PRINT_STRT HOTEND=210\n",
            "1 look? x1 PRINT_STRT is not known",
            "print_start HOTEND=210\n",
        ),
        case(
            Check::Instructions,
            "G01 X10\n",
            "1 harms x1 G01 is not G1",
            "G1 X10\n",
        ),
        case(
            Check::Instructions,
            "G29\n",
            "1 look x1 Klipper has no G29",
            "BED_MESH_CALIBRATE\n",
        ),
        case(
            Check::Instructions,
            "G20\n",
            "1 ends x1 Klipper refuses G20",
            "G21\n",
        ),
        case(
            Check::Instructions,
            "SET_RETRACTION RETRACT_LENGTH=1\n",
            "1 look x1 SET_RETRACTION is not set up on this printer",
            "EXCLUDE_OBJECT_DEFINE NAME=a\n",
        ),
        case(
            Check::Instructions,
            "# a comment of another kind\n",
            "1 look x1 A comment Klipper does not see as one",
            "; a comment\n",
        ),
        case(
            Check::Instructions,
            "???\n",
            "1 look x1 Not an instruction",
            "\n   \n",
        ),
        case(
            Check::Instructions,
            "G28\nM84",
            "2 look x1 The last line is not carried out",
            "G28\nM84\n; the end",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn values_klipper_cannot_read_are_found_and_the_ones_it_can_are_not() {
    let cases = [
        case(
            Check::Parameters,
            "G1 X10,5\n",
            "1 ends x1 X of G1 is “10,5”, not a number",
            "G1 X10.5\n",
        ),
        case(
            Check::Parameters,
            "M104 S\n",
            "1 ends x1 S of M104 has no value",
            "M104 S0\n",
        ),
        case(
            Check::Parameters,
            "SET_PRESSURE_ADVANCE ADVANCE=0.05 fast\n",
            "1 ends x1 “fast” after SET_PRESSURE_ADVANCE has no =",
            "SET_PRESSURE_ADVANCE ADVANCE=0.05\n",
        ),
        case(
            Check::Parameters,
            "RESPOND MSG=\"half a text\n",
            "1 ends x1 A quote after RESPOND is never closed",
            "RESPOND MSG=\"a text\"\n",
        ),
        case(
            Check::Parameters,
            "EXCLUDE_OBJECT_START\n",
            "1 ends x1 EXCLUDE_OBJECT_START is missing its NAME",
            "EXCLUDE_OBJECT_START NAME=a\n",
        ),
        case(
            Check::Parameters,
            "SET_PRESSURE_ADVANCE ADVANCED=0.05\n",
            "1 look x1 SET_PRESSURE_ADVANCE knows no ADVANCED",
            "SET_PRESSURE_ADVANCE advance=0.05\n",
        ),
        case(
            Check::Parameters,
            "G1 X10 F0\n",
            "1 ends x1 A move without speed",
            "G1 X10 F1\n",
        ),
        case(
            Check::Parameters,
            "G28\nG91\nG2 X10 I5\n",
            "3 ends x1 An arc Klipper cannot draw",
            "G28\nG90\nG1 X20 Y20\nG2 X10 I-5\n",
        ),
        case(
            Check::Parameters,
            "G2 X10 Y10 R5\n",
            "1 ends x1 An arc Klipper cannot draw",
            "G2 X10 Y10 J5\n",
        ),
        case(
            Check::Parameters,
            "G3 X10 Y10\n",
            "1 ends x1 An arc Klipper cannot draw",
            "G3 X10 Y10 I0 J5\n",
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn objects_that_do_not_begin_and_end_in_turn_are_found() {
    let begin = "EXCLUDE_OBJECT_START NAME=a\n";
    let end = "EXCLUDE_OBJECT_END NAME=a\n";

    let cases = [
        case(
            Check::Objects,
            begin,
            "1 look x1 The object A never ends",
            format!("{begin}{end}"),
        ),
        case(
            Check::Objects,
            end,
            "1 look x1 The object A ends without having begun",
            format!("{begin}EXCLUDE_OBJECT_END\n"),
        ),
        case(
            Check::Objects,
            format!("{begin}EXCLUDE_OBJECT_END NAME=b\n"),
            "2 look x1 B ends while A is being printed",
            format!("{begin}EXCLUDE_OBJECT_END NAME=A\n"),
        ),
        case(
            Check::Objects,
            format!("{begin}EXCLUDE_OBJECT_START NAME=b\n{end}"),
            "1 look x1 The object A never ends",
            format!("{begin}{end}{begin}{end}"),
        ),
    ];

    assert_cases(&printer(), &cases);
}

#[test]
fn an_arc_without_its_section_leaves_a_hole_in_the_print() {
    let mut settings = settings();

    settings.as_object_mut().unwrap().remove("gcode_arcs");

    let without = Printer::from_settings(&settings);

    assert_eq!(
        all_told(&check_on(&without, "G2 X10 Y10 J5\n")),
        ["1 harms x1 G2 is not set up on this printer"]
    );
}

#[test]
fn an_instruction_is_only_surely_unknown_where_every_name_is_known() {
    let heard = printer().with_help(["PALETTE_LOAD"]);
    let every = printer().with_every_instruction(["G1", "RESPOND"]);

    assert_eq!(
        all_told(&check("SOMETHING_ELSE\n")),
        ["1 look? x1 SOMETHING_ELSE is not known"]
    );
    assert_eq!(
        all_told(&check_on(&every, "SOMETHING_ELSE\n")),
        ["1 look x1 SOMETHING_ELSE is not known"]
    );

    assert_nothing_found(&check_on(&heard, "PALETTE_LOAD\n"));
    assert_nothing_found(&check_on(&Printer::unknown(), "SOMETHING_ELSE\n"));
}

#[test]
fn a_macro_of_the_name_makes_an_instruction_of_other_printers_known() {
    let with_a_change = with("gcode_macro M600", serde_json::json!({"gcode": "PAUSE"}));

    assert_eq!(
        all_told(&check("M600\n")),
        ["1 look x1 Klipper has no M600"]
    );

    assert_nothing_found(&check_on(&with_a_change, "M600\n"));
}

#[test]
fn what_slicers_always_write_and_klipper_can_do_without_is_not_told() {
    let gcode = "M201 X500 Y500\nM203 X200\nM205 X8\nM211 S0\nM413 S0\nM862.3 P \"MK3S\"\nT0\nG21\nM73 P0 R95\n";

    assert_nothing_found(&check(gcode));
}

#[test]
fn cartographer_and_scanner_commands_need_their_section() {
    let cartographer = with("cartographer", serde_json::json!({}));
    let scanner = with("scanner", serde_json::json!({}));

    assert_nothing_found(&check_on(
        &cartographer,
        "G28\nCARTOGRAPHER_TOUCH_HOME\nCARTOGRAPHER_QUERY FIELD=scan\n",
    ));
    assert_nothing_found(&check_on(
        &scanner,
        "PROBE_SWITCH MODE=scan\nCARTOGRAPHER_MODEL_SELECT NAME=default\nCARTOGRAPHER_QUERY\n",
    ));

    assert_eq!(
        all_told(&check("G28\nCARTOGRAPHER_TOUCH_HOME\n")),
        ["2 look x1 CARTOGRAPHER_TOUCH_HOME is not set up on this printer"]
    );
    assert_eq!(
        all_told(&check("PROBE_SWITCH MODE=scan\n")),
        ["1 look x1 PROBE_SWITCH is not set up on this printer"]
    );
    assert_eq!(
        all_told(&check("CARTOGRAPHER_QUERY\n")),
        ["1 look x1 CARTOGRAPHER_QUERY is not set up on this printer"]
    );
}
