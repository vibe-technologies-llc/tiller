use proptest::{collection::vec, prelude::*};
use tiller_gcode::language::{
    Explanation, LineState, Meaning, OwnInstruction, OwnParameter, Reference,
};

use super::{
    REFERENCE,
    lines::{fixtures, line, line_of_a_macro, line_of_a_macro_as_somebody_types_it},
};

fn explained(line: &str, place: &str) -> Explanation {
    let at = line.find(place).unwrap();

    REFERENCE
        .explain(line.as_bytes(), LineState::FILE, at)
        .unwrap()
}

fn assert_every_place_is_explained_soundly(line: &[u8], before: LineState) {
    for at in 0..=line.len() + 1 {
        let Some(explained) = REFERENCE.explain(line, before, at) else {
            continue;
        };

        assert!(explained.range.end <= line.len());
        assert!(!explained.title.is_empty() && !explained.summary.is_empty());

        if let Ok(text) = str::from_utf8(line) {
            assert!(text.get(explained.range.clone()).is_some(), "{text:?}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1500))]

    #[test]
    fn any_place_in_any_bytes_is_explained_without_a_panic(bytes in vec(any::<u8>(), 0..40)) {
        assert_every_place_is_explained_soundly(&bytes, LineState::FILE);
        assert_every_place_is_explained_soundly(&bytes, LineState::MACRO);
    }

    #[test]
    fn any_place_in_any_line_is_explained_without_a_panic(
        line in line(),
        in_a_macro in prop_oneof![line_of_a_macro(), line_of_a_macro_as_somebody_types_it()],
    ) {
        assert_every_place_is_explained_soundly(line.as_bytes(), LineState::FILE);
        assert_every_place_is_explained_soundly(in_a_macro.as_bytes(), LineState::MACRO);
    }
}

#[test]
fn a_whole_line_is_said_in_words() {
    let said = [
        (
            "M190 S60",
            "Sets the bed to 60 °C and waits until it is there",
        ),
        ("M104 S0", "Turns the nozzle heater off"),
        ("M106 S127.5", "Sets the part fan to 50%"),
        ("G4 P500", "Waits for 0.5 s"),
        ("G28", "Homes all axes"),
        ("G28 X Y", "Homes X Y"),
        (
            "SET_FAN_SPEED FAN=\"my fan\" SPEED=0.5",
            "Sets the fan “my fan” to 50%",
        ),
        (
            "G1 X10 F750",
            "Moves in a straight line, X 10 mm, at 12.5 mm a second",
        ),
    ];

    for (line, wanted) in said {
        assert_eq!(explained(line, "").here.as_deref(), Some(wanted), "{line}");
    }
}

#[test]
fn a_value_is_said_in_its_unit() {
    let values = [
        ("G1 X10 F750", "F", "12.5 mm a second"),
        ("G1 X10 F750", "X", "10 mm"),
        ("M109 S215", "S", "215 °C"),
        ("M106 S255", "S", "100%"),
        ("SET_FAN_SPEED FAN=a SPEED=0.5", "SPEED=", "50%"),
    ];

    for (line, place, wanted) in values {
        assert_eq!(
            explained(line, place).here.as_deref(),
            Some(wanted),
            "{line}"
        );
    }
}

#[test]
fn an_instruction_lists_its_parameters_with_what_was_written_and_what_was_not() {
    let explained = explained("SET_LED LED=lamp RED=1", "SET_LED");

    let parameter = |name: &str| {
        explained
            .parameters
            .iter()
            .find(|parameter| parameter.name == name)
            .unwrap()
    };

    assert_eq!(parameter("LED").value.as_deref(), Some("lamp"));
    assert_eq!(parameter("LED").range, Some(8..16));
    assert_eq!(parameter("GREEN").value, None);
    assert!(parameter("GREEN").without_it.is_some());
}

#[test]
fn what_is_missing_or_wrong_is_named() {
    let missing = explained("SET_PIN VALUE=1", "SET_PIN").trouble.unwrap();
    let wrong = explained("G1 X1..2", "X").trouble.unwrap();
    let refused = explained("G20", "G20").trouble.unwrap();

    assert!(missing.contains("PIN"), "{missing}");
    assert!(wrong.contains("1..2"), "{wrong}");
    assert!(refused.contains("refuses"), "{refused}");
}

#[test]
fn what_klipper_lacks_says_what_to_use_instead() {
    let level = explained("G29", "G29");
    let padded = explained("G01 X5", "G01");

    assert!(level.instead.unwrap().contains("BED_MESH_CALIBRATE"));
    assert!(padded.instead.unwrap().contains("G1"));
}

#[test]
fn an_unknown_one_says_so() {
    for (line, place) in [("FROBNICATE A=1", "F"), ("M12345", "M"), (";TYPE:Woo", ";")] {
        assert!(!explained(line, place).is_known, "{line}");
    }
}

#[test]
fn features_of_every_slicer_are_known() {
    let features = [
        ";TYPE:External perimeter",
        ";TYPE:Internal infill",
        ";TYPE:Support material interface",
        ";TYPE:Wipe tower",
        ";TYPE:Outer wall",
        "; FEATURE: Outer wall",
        "; FEATURE: Sparse infill",
        "; FEATURE: Prime tower",
        ";TYPE:Ironing",
        ";TYPE:Bridge",
        ";TYPE:WALL-OUTER",
        ";TYPE:SKIRT",
        ";TYPE:FILL",
        ";TYPE:SUPPORT-INTERFACE",
        ";TYPE:PRIME-TOWER",
        ";TYPE:OUTER-PERIMETER",
        ";TYPE:SOLID-FILL",
        "; feature outer perimeter",
        "; feature infill",
        "; feature support",
    ];

    for line in features {
        let explained = explained(line, ";");

        assert!(explained.is_known, "{line}");
        assert_eq!(explained.about, Meaning::Feature, "{line}");
    }
}

#[test]
fn every_feature_in_every_slicers_file_is_known() {
    for (name, text) in fixtures() {
        for line in text.split(|byte| *byte == b'\n') {
            let Some(explained) = REFERENCE.explain(line, LineState::FILE, 0) else {
                continue;
            };

            let is_all_right = explained.about != Meaning::Feature || explained.is_known;

            assert!(is_all_right, "{name}: {}", String::from_utf8_lossy(line));
        }
    }
}

#[test]
fn a_block_is_explained_as_what_it_is() {
    let picture = explained("; thumbnail begin 32x32 1234", ";");
    let setting = explained("; layer_height = 0.2", ";");

    assert_eq!(picture.about, Meaning::Picture);
    assert_eq!(setting.about, Meaning::Setting);
}

#[test]
fn the_printers_macros_fill_what_we_lack_and_win_over_nothing() {
    let lifted = OwnInstruction {
        parameters: vec![OwnParameter {
            name: "HEIGHT".to_owned(),
            default: Some("5".to_owned()),
        }],
        ..OwnInstruction::new("lift_head", Some("Lifts the head".to_owned()))
    };
    let of_klipper = OwnInstruction::new("G28", Some("Something else".to_owned()));
    let of_marlin = OwnInstruction::new("M600", Some("Changes the filament here".to_owned()));

    let reference = Reference::new([lifted, of_klipper, of_marlin]);

    let summary = |line: &str| {
        reference
            .explain(line.as_bytes(), LineState::FILE, 0)
            .unwrap()
            .summary
    };

    let lift = reference.explain(b"LIFT_HEAD", LineState::FILE, 0).unwrap();
    let height = &lift.parameters[0];

    assert!(lift.is_known);
    assert_eq!(lift.summary, "Lifts the head");
    assert_eq!(height.name, "HEIGHT");
    assert!(height.without_it.as_ref().unwrap().contains('5'));
    assert_ne!(summary("G28"), "Something else");
    assert_eq!(summary("M600"), "Changes the filament here");
}
