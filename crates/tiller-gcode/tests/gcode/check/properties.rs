use std::mem;

use proptest::{collection::vec, prelude::*, sample::select};
use tiller_gcode::{
    check::{Checker, Printer, Rendering, Report, Tests, check_macro},
    language::{FormatOptions, Formatter, LineState, apply},
};

use super::{
    lines,
    shared::{REFERENCE, check_on, printer, with},
};

const NUMBERS: [&str; 16] = [
    "0", "0.2", "1", "-1", "5", "10", "10.50", "50", "-50", "100", "200", "210", "300", "3000",
    "24000", "1e9",
];

fn statement() -> impl Strategy<Value = String> {
    let number = || select(&NUMBERS[..]);

    let words = vec(
        (
            select(vec!["X", "Y", "Z", "E", "F", "I", "J", "S", "P"]),
            number(),
        ),
        0..5,
    )
    .prop_map(|words| {
        words
            .into_iter()
            .flat_map(|(letter, number)| [" ", letter, number])
            .collect::<String>()
    });

    let lettered = (
        select(vec![
            "G0", "G1", "G1", "G1", "g1", "G2", "G3", "G4", "G28", "G90", "G91", "G92", "M82",
            "M83", "M84", "M104", "M109", "M140", "M190", "M204", "M220", "M221",
        ]),
        words,
    )
        .prop_map(|(name, words)| name.to_owned() + &words);

    let spelled = (
        select(vec![
            "SET_GCODE_OFFSET MOVE=1 Z={}",
            "SET_GCODE_OFFSET Z_ADJUST={}",
            "SAVE_GCODE_STATE NAME=a",
            "RESTORE_GCODE_STATE NAME=a MOVE={}",
            "SET_HEATER_TEMPERATURE HEATER=extruder TARGET={}",
            "TEMPERATURE_WAIT SENSOR=extruder MINIMUM={}",
            "TURN_OFF_HEATERS",
            "ACTIVATE_EXTRUDER EXTRUDER=extruder",
            "PRINT_START HOTEND={}",
            "BEEP",
            "BED_MESH_CALIBRATE",
            "SET_VELOCITY_LIMIT VELOCITY={}",
            "SET_STEPPER_ENABLE STEPPER=stepper_x ENABLE={}",
            "EXCLUDE_OBJECT_START NAME=a",
            "EXCLUDE_OBJECT_END NAME=a",
            "PID_CALIBRATE HEATER=extruder TARGET={}",
        ]),
        number(),
    )
        .prop_map(|(name, number)| name.replace("{}", number));

    prop_oneof![5 => lettered, 2 => spelled].prop_map(|statement| statement + "\n")
}

fn gcode() -> impl Strategy<Value = String> {
    vec(prop_oneof![3 => statement(), 1 => lines::line()], 0..40).prop_map(|lines| lines.concat())
}

fn formatted(gcode: &str) -> String {
    let mut formatter = Formatter::new(&REFERENCE, FormatOptions::default(), LineState::FILE);

    let lines: Vec<u8> = gcode
        .as_bytes()
        .split_inclusive(|byte| *byte == b'\n')
        .flat_map(|line| {
            let edits = formatter.line(line);

            apply(line, &edits)
        })
        .collect();

    String::from_utf8(lines).unwrap()
}

fn assert_places_are_in_the_text(gcode: &str, report: &Report) {
    for place in report
        .findings
        .iter()
        .filter_map(|finding| finding.first.as_ref())
    {
        let starts_at = usize::try_from(place.starts_at).unwrap();
        let number = usize::try_from(place.line).unwrap();
        let line = gcode.split('\n').nth(number - 1).unwrap();

        assert!(gcode[starts_at..].starts_with(line));
        assert!(place.range.start <= place.range.end);
        assert!(place.range.end <= line.len(), "{place:?} in {line:?}");
    }
}

proptest! {
    #[test]
    fn no_file_is_too_strange_to_be_checked(gcode in gcode()) {
        for printer in [printer(), Printer::unknown()] {
            assert_places_are_in_the_text(&gcode, &check_on(&printer, &gcode));
        }
    }

    #[test]
    fn a_formatted_file_has_the_same_findings(gcode in gcode()) {
        let outline = |report: &Report| {
            report
                .findings
                .iter()
                .map(|finding| {
                    let kind = mem::discriminant(&finding.problem);

                    (kind, finding.certainty, finding.count)
                })
                .collect::<Vec<_>>()
        };

        let tidy = formatted(&gcode);

        prop_assert_eq!(
            outline(&check_on(&printer(), &gcode)),
            outline(&check_on(&printer(), &tidy)),
            "{:?} became {:?}",
            gcode,
            tidy
        );
    }

    #[test]
    fn it_does_not_matter_in_which_pieces_a_file_arrives(gcode in gcode(), size in 1_usize..50) {
        let printer = printer();
        let mut checker = Checker::new(&REFERENCE, &printer, Tests::default());

        for piece in gcode.as_bytes().chunks(size) {
            checker.read(piece);
        }

        prop_assert_eq!(checker.finish(), check_on(&printer, &gcode));
    }

    #[test]
    fn no_bytes_are_too_strange_to_be_checked(bytes in vec(any::<u8>(), 0..400)) {
        let printer = printer();
        let mut checker = Checker::new(&REFERENCE, &printer, Tests::default());

        checker.read(&bytes);

        prop_assert!(checker.finish().is_complete);
    }

    #[test]
    fn no_macro_is_too_strange_to_be_checked(
        lines in vec(
            prop_oneof![
                lines::line_of_a_macro(),
                lines::line_of_a_macro_as_somebody_types_it(),
            ],
            0..12,
        ),
    ) {
        let gcode = lines.concat();
        let printer = with("gcode_macro TRIED", serde_json::json!({"gcode": gcode}));

        let plain = check_macro(
            &gcode,
            &Rendering::NotHere,
            &REFERENCE,
            &printer,
            Tests::default(),
        );

        assert_places_are_in_the_text(&gcode, &plain);

        #[cfg(feature = "rendering")]
        {
            let rendering = tiller_gcode::check::render_macro(
                "TRIED",
                &gcode,
                &super::shared::settings(),
            );

            let tried = check_macro(&gcode, &rendering, &REFERENCE, &printer, Tests::default());

            assert_places_are_in_the_text(&gcode, &tried);
            prop_assert!(tried.findings.len() >= plain.findings.len());
        }
    }
}
