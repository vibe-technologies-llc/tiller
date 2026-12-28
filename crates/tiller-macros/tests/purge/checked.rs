use std::ops::ControlFlow;

use serde_json::{Value, json};
use tiller_gcode::{
    check::{
        Check, Looked, Printer as KnownPrinter, Rendering, Tests, TriedOut, check_file,
        check_macro, render_macro,
    },
    language::Reference,
};
use tiller_macros::{PAUSE, PURGE, TIMELAPSE};

use crate::{
    bed_mesh::MeshSection,
    printer::{Call, Printer, Rect},
    render::{render, render_mesh, render_park},
    section::MacroSection,
};

const PART: Rect = Rect {
    minimum: [90.0, 90.0],
    maximum: [130.0, 120.0],
};

fn square(size: f64) -> Printer {
    let mut printer = Printer::cartesian(size, size).with_parts(&[PART]);

    printer.mesh = Some(MeshSection::rectangular(
        [15.0; 2],
        [size - 15.0; 2],
        [5, 5],
    ));
    printer
}

fn printers() -> [Printer; 4] {
    let mut round = Printer::delta(120.0).with_parts(&[Rect::new([-20.0; 2], [20.0; 2])]);

    round.mesh = Some(MeshSection::round(100.0, 9));

    [square(180.0), square(235.0), square(350.0), round]
}

fn all_sections() -> impl Iterator<Item = MacroSection> {
    [PURGE, TIMELAPSE, PAUSE]
        .into_iter()
        .flat_map(MacroSection::read_all)
}

fn settings_of(printer: &Printer) -> Value {
    let mut settings = printer.status()["configfile"]["settings"].clone();

    for (axis, name) in ["stepper_x", "stepper_y", "stepper_z"]
        .into_iter()
        .enumerate()
    {
        settings[name] = json!({
            "position_min": printer.axis_minimum[axis],
            "position_max": printer.axis_maximum[axis],
            "homing_positive_dir": false,
        });
    }

    for section in [
        "exclude_object",
        "virtual_sdcard",
        "pause_resume",
        "bed_mesh",
    ] {
        if settings.get(section).is_none() {
            settings[section] = json!({});
        }
    }

    for section in all_sections() {
        settings[format!("gcode_macro {}", section.name)] = json!(section.options);
    }

    settings
}

#[test]
fn what_our_macros_write_passes_the_check_inside_a_file() {
    for printer in printers() {
        let known = KnownPrinter::from_settings(&settings_of(&printer));
        let call = Call::default();

        for rendered in [
            render(&printer, &call),
            render_park(&printer, &call),
            render_mesh(&printer, &call),
        ] {
            assert_eq!(rendered.refusal, None);

            let gcode = format!(
                "G28\nM109 S210\nG90\nG1 X0 Y0 Z10 F3000\n{}\nG1 X10 Y10 Z5 F3000\nTURN_OFF_HEATERS\n",
                rendered.gcode.join("\n")
            );

            let report = check_file(
                gcode.as_bytes(),
                &Reference::default(),
                &known,
                Tests::default(),
                |_| ControlFlow::Continue(()),
            )
            .unwrap();

            assert_eq!(report.not_followed, Vec::<String>::new());
            assert!(report.findings.is_empty(), "{:?}\n{gcode}", report.findings);
        }
    }
}

#[test]
fn our_macros_themselves_pass_the_check_as_an_editor_would_run_it() {
    for printer in printers() {
        let settings = settings_of(&printer);
        let known = KnownPrinter::from_settings(&settings);

        for section in all_sections() {
            let gcode = section.gcode();
            let rendering = render_macro(&section.name, gcode, &settings);

            let report = check_macro(
                gcode,
                &rendering,
                &Reference::default(),
                &known,
                Tests::default(),
            );

            assert!(matches!(rendering, Rendering::Done(_)), "{rendering:?}");
            assert_eq!(report.tried_out, TriedOut::WithDefaults);
            assert!(report.checks.contains(&(Check::Templates, Looked::Fully)));
            assert!(report.findings.is_empty(), "{:?}", report.findings);
        }
    }
}
