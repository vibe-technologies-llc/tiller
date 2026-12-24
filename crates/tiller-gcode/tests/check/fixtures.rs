use std::{fs, path::Path};

use tiller_gcode::check::{Certainty, Printer, Report, Severity};

use crate::shared::{all_told, check_on, printer};

const FIXTURES: [(&str, &[&str]); 20] = [
    (
        "bambu-studio",
        &[
            "40 ends? x9 X moves before homing",
            "40 ends? x6 Y moves before homing",
            "40 ends? x3 Z moves before homing",
            "50 look x9 Faster than this printer is set up for",
        ],
    ),
    ("cura", &[]),
    (
        "ice-sl",
        &["22 ends? x3 Filament pushed through a cold nozzle"],
    ),
    (
        "idea-maker",
        &[
            "15 look x1 Nothing turns the bed off",
            "27 ends? x2 Z moves before homing",
        ],
    ),
    (
        "kiri-moto",
        &[
            "11 look x1 Nothing turns the bed off",
            "12 look x1 Nothing turns the nozzle off",
        ],
    ),
    (
        "orca-slicer",
        &["39 look x6 Faster than this printer is set up for"],
    ),
    ("prusa-slicer", &["28 look x1 Nothing turns the bed off"]),
    (
        "real-bambu-studio",
        &[
            "648 look? x2 M639 is not known",
            "666 look x12 SET_VELOCITY_LIMIT knows no ACCEL_TO_DECEL",
            "668 look x25 Faster than this printer is set up for",
            "992 look x7 More acceleration than this printer is set up for",
        ],
    ),
    ("real-cura-brim", &[]),
    ("real-cura-default", &[]),
    ("real-cura-none", &[]),
    ("real-cura-skirt", &[]),
    ("real-cura-two", &[]),
    ("real-kiri-moto", &[]),
    (
        "real-prusa-slicer",
        &["23 look x1 Nothing turns the bed off"],
    ),
    (
        "real-super-slicer",
        &["38 look x1 Nothing turns the bed off"],
    ),
    ("simplify3d-4", &["24 look x1 Nothing turns the bed off"]),
    (
        "simplify3d-5",
        &[
            "21 ends? x5 X moves before homing",
            "21 ends? x3 Y moves before homing",
            "22 ends? x2 Z moves before homing",
            "23 ends? x4 Filament pushed through a cold nozzle",
        ],
    ),
    (
        "super-slicer",
        &[
            "25 look? x1 START_PRINT is not known",
            "50 look? x1 END_PRINT is not known",
        ],
    ),
    (
        "unknown",
        &[
            "3 look x1 Nothing turns the bed off",
            "4 look x1 Nothing turns the nozzle off",
            "5 look x1 Klipper has no M191",
        ],
    ),
];

fn check_fixture(name: &str, printer: &Printer) -> Report {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(format!("{name}.gcode"));

    check_on(printer, &fs::read_to_string(path).unwrap())
}

fn assert_nothing_harmful(name: &str, report: &Report) {
    for finding in &report.findings {
        let is_refused_for_sure =
            finding.severity() == Severity::EndsThePrint && finding.certainty == Certainty::Certain;

        assert_ne!(finding.severity(), Severity::CanHarm, "{name}: {finding:?}");
        assert!(!is_refused_for_sure, "{name}: {finding:?}");
    }
}

#[test]
fn what_slicers_write_is_told_as_it_is_and_nothing_of_it_is_called_harmful() {
    for (name, expected) in FIXTURES {
        let report = check_fixture(name, &printer());

        assert_eq!(all_told(&report), expected, "{name}");

        assert_nothing_harmful(name, &report);
    }
}

#[test]
fn what_slicers_write_is_not_called_harmful_without_a_printer_either() {
    for (name, _) in FIXTURES {
        assert_nothing_harmful(name, &check_fixture(name, &Printer::unknown()));
    }
}

#[test]
fn every_fixture_is_in_the_table() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");

    let mut found: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();

            (path.extension()? == "gcode")
                .then(|| path.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .collect();

    found.sort();

    assert_eq!(found, FIXTURES.map(|(name, _)| name));
}
