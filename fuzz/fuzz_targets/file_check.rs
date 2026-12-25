#![no_main]

use std::{mem, sync::LazyLock};

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::{assert_places_are_in_the_text, pieces};
use tiller_gcode::{
    check::{Checker, Printer, Report, Tests, check_lines},
    language::{FormatOptions, Formatter, LineState, apply},
};

use crate::shared::{REFERENCE, check_with, printer};

#[allow(dead_code)]
#[path = "../../crates/tiller-gcode/tests/gcode/check/shared.rs"]
mod shared;

static PRINTERS: LazyLock<[Printer; 2]> = LazyLock::new(|| [printer(), Printer::unknown()]);

fn tests() -> Tests {
    use tiller_gcode::check::OwnTest;

    Tests {
        own: vec![
            OwnTest::NozzleAtMost(250.0),
            OwnTest::HeightAtLeast(0.1),
            OwnTest::SpeedAtMost(200.0),
            OwnTest::Never("G29".to_owned()),
            OwnTest::Always("PRINT_END".to_owned()),
        ],
        ..Tests::default()
    }
}

fn outline(report: &Report) -> impl PartialEq + std::fmt::Debug {
    report
        .findings
        .iter()
        .map(|finding| {
            let kind = mem::discriminant(&finding.problem);

            (kind, finding.certainty, finding.count)
        })
        .collect::<Vec<_>>()
}

fn formatted(gcode: &[u8]) -> Vec<u8> {
    let mut formatter = Formatter::new(&REFERENCE, FormatOptions::default(), LineState::FILE);

    let edits = formatter.text(gcode);

    apply(gcode, &edits)
}

fuzz_target!(|gcode: &[u8]| {
    for printer in &*PRINTERS {
        let at_once = check_with(gcode, printer, tests());
        let mut checker = Checker::new(&REFERENCE, printer, tests());

        for piece in pieces(gcode) {
            checker.read(piece);
        }

        assert_eq!(checker.finish(), at_once);
        assert_places_are_in_the_text(gcode, &at_once.findings);
        assert_places_are_in_the_text(gcode, &check_lines(gcode, &REFERENCE, printer, tests()));

        let _ = at_once.summary();

        assert_eq!(
            outline(&check_with(&formatted(gcode), printer, tests())),
            outline(&at_once)
        );
    }
});
