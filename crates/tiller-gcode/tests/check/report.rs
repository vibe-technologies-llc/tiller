use tiller_gcode::check::{Check, Looked, Printer};

use crate::shared::{all_told, assert_nothing_found, check, check_on};

#[test]
fn a_clean_result_says_what_was_checked_and_who_has_the_last_word() {
    let summary = check("G28\n").summary();

    assert_eq!(
        summary,
        "Nothing was found. 1 line was looked at, for 18 of 19 kinds of trouble. Klipper has the last word on what the printer does."
    );
}

#[test]
fn nothing_is_ever_called_safe() {
    let gcodes = [
        "",
        "G28\n",
        "G28",
        "M104 S300\nG1 X900 E400\nPRINT_START\nG20\nM112\n",
        "SET_KINEMATIC_POSITION\nSET_TMC_CURRENT STEPPER=stepper_x CURRENT=9\nG29\n",
    ];

    let words = gcodes.iter().flat_map(|gcode| {
        let known = check(gcode);
        let unknown = check_on(&Printer::unknown(), gcode);

        [known, unknown].into_iter().flat_map(|report| {
            let findings = report.findings.iter().flat_map(|finding| {
                [
                    finding.problem.title(),
                    finding.problem.explanation(),
                    finding.severity().in_words().to_owned(),
                    finding.certainty.in_words().to_owned(),
                ]
            });

            findings.chain([report.summary()]).collect::<Vec<String>>()
        })
    });

    let of_the_checks = Check::ALL
        .iter()
        .flat_map(|check| [check.title().to_owned(), check.summary().to_owned()]);

    for text in words.chain(of_the_checks) {
        let text = text.to_lowercase();

        assert!(!text.contains("safe"), "{text}");
        assert!(!text.contains("secure"), "{text}");
        assert!(!text.contains("no danger"), "{text}");
    }
}

#[test]
fn without_a_printer_only_what_needs_none_is_checked_and_that_is_said() {
    let gcode =
        "G28\nM109 S290\nG1 X900 F90000\nM204 S90000\nG1 Z-1\nM104 S900\nSAVE_CONFIG\nM104 S0\n";

    let report = check_on(&Printer::unknown(), gcode);

    assert_eq!(
        all_told(&report),
        [
            "5 harms x1 The nozzle goes into the bed",
            "6 harms? x1 900 °C is too hot for the nozzle",
            "7 ends x1 SAVE_CONFIG ends the print",
        ]
    );
    assert!(!report.knows_the_printer);
    assert!(
        report
            .checks
            .contains(&(Check::Reach, Looked::NeedsThePrinter))
    );
    assert!(
        report
            .checks
            .contains(&(Check::Temperatures, Looked::WithoutLimits))
    );
    assert!(report.summary().contains("limits are not known"));
}

#[test]
fn macros_that_were_not_followed_are_named() {
    let report = check("PRINT_START HOTEND=200\nG1 X10\nBEEP\nPRINT_END\n");

    assert_eq!(report.not_followed, ["BEEP", "PRINT_END", "PRINT_START"]);
    assert!(
        report
            .summary()
            .contains("What these do was not looked at: BEEP, PRINT_END, PRINT_START.")
    );

    assert_nothing_found(&report);
}
