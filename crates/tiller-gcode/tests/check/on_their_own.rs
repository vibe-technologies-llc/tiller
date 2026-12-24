use tiller_gcode::check::{Certainty, Check, Severity, Tests, check_lines};

use crate::shared::{REFERENCE, printer};

fn told(gcode: &[u8], tests: Tests) -> Vec<(u64, u64, String)> {
    check_lines(gcode, &REFERENCE, &printer(), tests)
        .into_iter()
        .map(|found| {
            let place = found.first.unwrap();

            (place.line, place.starts_at, found.problem.title())
        })
        .collect()
}

#[test]
fn a_line_on_its_own_tells_what_can_be_seen_in_it_alone() {
    let found = check_lines(b"M140 S600\n", &REFERENCE, &printer(), Tests::default());

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity(), Severity::EndsThePrint);
    assert_eq!(found[0].certainty, Certainty::Certain);
    assert_eq!(found[0].first.as_ref().unwrap().range, 5..9);
}

#[test]
fn what_hangs_on_the_lines_before_is_not_told() {
    let from_the_middle_of_a_file = b"G1 X10 Y10 E2 F1500\nG1 X240\nEXCLUDE_OBJECT_END\n";

    assert_eq!(told(from_the_middle_of_a_file, Tests::default()), []);
}

#[test]
fn the_same_mistake_is_told_at_every_line_that_has_it() {
    let places: Vec<_> = told(b"M140 S600\nG28\nM140 S600", Tests::default())
        .into_iter()
        .map(|(line, starts_at, _)| (line, starts_at))
        .collect();

    assert_eq!(places, [(1, 0), (3, 14)]);
}

#[test]
fn a_check_switched_off_says_nothing_of_a_line_either() {
    let without_heat = Tests {
        switched_off: [Check::Temperatures].into(),
        ..Tests::default()
    };

    assert_eq!(told(b"M140 S600\n", without_heat), []);
}
