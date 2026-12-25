use std::collections::BTreeSet;

use serde_json::json;
use tiller_gcode::check::{Check, Looked, OwnTest, Report, Tests};

use super::shared::{OFF, READY, REFERENCE, all_told, assert_nothing_found, check_with, printer};

fn check_against(own: OwnTest, gcode: &str) -> Report {
    let tests = Tests {
        own: vec![own],
        switched_off: BTreeSet::new(),
    };

    check_with(gcode.as_bytes(), &printer(), tests)
}

#[test]
fn a_test_of_the_owners_is_set_off_by_what_breaks_it_and_by_nothing_near() {
    let cases = [
        (
            OwnTest::NozzleAtMost(240.0),
            "M104 S250\nM104 S0\n",
            "1 harms x1 Your own test: Nozzle at most 240 °C",
            "M104 S240\nM140 S100\nTURN_OFF_HEATERS\n",
        ),
        (
            OwnTest::BedAtMost(80.0),
            "M140 S90\nM140 S0\n",
            "1 harms x1 Your own test: Bed at most 80 °C",
            "M140 S80\nM104 S200\nTURN_OFF_HEATERS\n",
        ),
        (
            OwnTest::SpeedAtMost(100.0),
            "G28\nG1 X10 F6600\n",
            "2 harms x1 Your own test: At most 100 mm a second",
            "G28\nG1 X10 F6000\n",
        ),
        (
            OwnTest::HeightAtLeast(0.1),
            "G28\nG1 Z0.05\n",
            "2 harms x1 Your own test: Nozzle never lower than 0.1 mm",
            "G28\nG1 Z0.1\n",
        ),
        (
            OwnTest::Never("m600".to_owned()),
            "M600\nM600\n",
            "1 harms x2 Your own test: Never M600",
            "M60\n; M600\nM117 M600\n",
        ),
        (
            OwnTest::Always("PRINT_START".to_owned()),
            "G28\n",
            "- harms x1 Your own test: Always PRINT_START",
            "print_start HOTEND=200\n",
        ),
    ];

    for (test, breaks_it, told, keeps_it) in cases {
        let broken = check_against(test.clone(), breaks_it);
        let kept = check_against(test, keeps_it);

        assert!(
            all_told(&broken).iter().any(|found| found == told),
            "{breaks_it} is told {:?}",
            all_told(&broken)
        );
        assert!(
            kept.findings
                .iter()
                .all(|finding| finding.problem.check().is_some()),
            "{keeps_it} is told {:?}",
            all_told(&kept)
        );
    }
}

#[test]
fn a_stopped_check_does_not_miss_what_may_still_come() {
    use tiller_gcode::check::Checker;

    let tests = Tests {
        own: vec![OwnTest::Always("PRINT_START".to_owned())],
        switched_off: BTreeSet::new(),
    };
    let printer = printer();

    let mut checker = Checker::new(&REFERENCE, &printer, tests);

    checker.read(b"M104 S200\n");

    let report = checker.stop();

    assert_nothing_found(&report);

    assert!(!report.is_complete);
    assert!(report.summary().contains("stopped"));
}

#[test]
fn a_check_that_is_switched_off_finds_nothing_and_stays_visible() {
    let gcode = format!("{READY}G1 X251\n{OFF}");
    let tests = Tests {
        own: Vec::new(),
        switched_off: BTreeSet::from([Check::Reach]),
    };

    let report = check_with(gcode.as_bytes(), &printer(), tests);

    assert_nothing_found(&report);

    assert!(report.checks.contains(&(Check::Reach, Looked::SwitchedOff)));
    assert!(report.checks.contains(&(Check::Homing, Looked::Fully)));
    assert_eq!(report.checks.len(), Check::ALL.len());
}

#[test]
fn the_tests_are_kept_as_plain_values() {
    let tests = Tests {
        own: vec![
            OwnTest::NozzleAtMost(250.0),
            OwnTest::Never("M600".to_owned()),
        ],
        switched_off: BTreeSet::from([Check::HeatLeftOn]),
    };
    let kept = json!({
        "own": [{"nozzle_at_most": 250.0}, {"never": "M600"}],
        "switched_off": ["heat_left_on"],
    });

    let empty: Tests = serde_json::from_value(json!({})).unwrap();

    assert_eq!(serde_json::to_value(&tests).unwrap(), kept);
    assert_eq!(serde_json::from_value::<Tests>(kept).unwrap(), tests);
    assert_eq!(empty, Tests::default());
}
