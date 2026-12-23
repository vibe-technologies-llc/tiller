use std::{ops::ControlFlow, sync::LazyLock};

use serde_json::{Value, json};
use tiller_gcode::{
    check::{Certainty, Check, Finding, Printer, Report, Severity, Tests, check_file},
    language::Reference,
};

pub static REFERENCE: LazyLock<Reference> = LazyLock::new(Reference::default);

pub const READY: &str = "G28\nM109 S210\nM83\nG1 X10 Y10 Z0.2 F3000\n";
pub const OFF: &str = "TURN_OFF_HEATERS\n";

pub fn settings() -> Value {
    json!({
        "printer": {"kinematics": "cartesian", "max_velocity": 300.0, "max_accel": 3000.0},
        "stepper_x": {"position_min": -5.0, "position_max": 250.0},
        "stepper_y": {"position_min": -5.0, "position_max": 210.0},
        "stepper_z": {
            "position_min": -3.0,
            "position_max": 200.0,
            "homing_positive_dir": false,
        },
        "extruder": {
            "nozzle_diameter": 0.4,
            "filament_diameter": 1.75,
            "min_temp": 5.0,
            "max_temp": 280.0,
            "min_extrude_temp": 170.0,
            "max_extrude_only_distance": 100.0,
            "max_extrude_cross_section": 0.64,
        },
        "heater_bed": {"min_temp": 0.0, "max_temp": 110.0},
        "heater_generic chamber": {"min_temp": 0.0, "max_temp": 70.0},
        "tmc2209 stepper_x": {"run_current": 0.8},
        "fan": {},
        "fan_generic hotend_fan": {},
        "fan_generic exhaust": {},
        "exclude_object": {},
        "gcode_arcs": {"resolution": 0.5},
        "idle_timeout": {"timeout": 600.0},
        "bed_mesh": {},
        "force_move": {"enable_force_move": true},
        "virtual_sdcard": {},
        "pause_resume": {},
        "display_status": {},
        "gcode_macro PRINT_START": {
            "gcode": "G28\nM109 S{params.HOTEND|int}\nM190 S60\nM82",
        },
        "gcode_macro PRINT_END": {"gcode": "TURN_OFF_HEATERS\nM84"},
        "gcode_macro BEEP": {"gcode": "RESPOND MSG=beep"},
    })
}

pub fn with(section: &str, options: Value) -> Printer {
    let mut settings = settings();

    settings[section] = options;

    Printer::from_settings(&settings)
}

pub fn printer() -> Printer {
    Printer::from_settings(&settings())
}

pub fn check_with(gcode: &[u8], printer: &Printer, tests: Tests) -> Report {
    check_file(gcode, &REFERENCE, printer, tests, |_| {
        ControlFlow::Continue(())
    })
    .unwrap()
}

pub fn check_on(printer: &Printer, gcode: &str) -> Report {
    check_with(gcode.as_bytes(), printer, Tests::default())
}

pub fn check(gcode: &str) -> Report {
    check_on(&printer(), gcode)
}

pub fn found_by(report: &Report, check: Check) -> Vec<&Finding> {
    report
        .findings
        .iter()
        .filter(|finding| finding.problem.check() == Some(check))
        .collect()
}

pub fn told(finding: &Finding) -> String {
    let severity = match finding.severity() {
        Severity::EndsThePrint => "ends",
        Severity::CanHarm => "harms",
        Severity::WorthALook => "look",
    };

    let certainty = match finding.certainty {
        Certainty::Certain => "",
        Certainty::Possible => "?",
    };

    let line = finding
        .first
        .as_ref()
        .map_or_else(|| "-".to_owned(), |place| place.line.to_string());

    format!(
        "{line} {severity}{certainty} x{} {}",
        finding.count,
        finding.problem.title()
    )
}

pub fn all_told(report: &Report) -> Vec<String> {
    report.findings.iter().map(told).collect()
}

pub fn assert_nothing_found(report: &Report) {
    assert_eq!(all_told(report), Vec::<String>::new());
}

pub struct Case {
    pub check: Check,
    pub sets_it_off: String,
    pub as_told: &'static str,
    pub does_not: String,
}

pub fn case(
    check: Check,
    sets_it_off: impl Into<String>,
    as_told: &'static str,
    does_not: impl Into<String>,
) -> Case {
    Case {
        check,
        sets_it_off: sets_it_off.into(),
        as_told,
        does_not: does_not.into(),
    }
}

pub fn assert_cases(printer: &Printer, cases: &[Case]) {
    for case in cases {
        let found = check_on(printer, &case.sets_it_off);
        let near = check_on(printer, &case.does_not);

        assert!(
            all_told(&found).iter().any(|told| told == case.as_told),
            "{}\n is told {:#?}\n and not {}",
            case.sets_it_off,
            all_told(&found),
            case.as_told
        );
        assert!(
            !found_by(&found, case.check).is_empty(),
            "{:?} is what finds {}",
            case.check,
            case.sets_it_off
        );
        assert_eq!(
            found_by(&near, case.check),
            Vec::<&Finding>::new(),
            "{}",
            case.does_not
        );
    }
}
