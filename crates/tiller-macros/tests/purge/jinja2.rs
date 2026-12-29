use std::{
    io::Write as _,
    process::{Command, Stdio},
};

use serde_json::{Value, json};
use tiller_macros::{MacroFile, PURGE};

use crate::{
    bed_mesh::MeshSection,
    printer::{Call, Printer, Rect},
    render::{Rendered, keeper_of_the_variables, render_macro},
};

const SCRIPT: &str = include_str!("render.py");

pub fn is_importable() -> bool {
    Command::new("python3")
        .args(["-I", "-c", "import jinja2"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn render_with_jinja2(file: MacroFile, cases: &[(&str, Printer, Call)]) -> Vec<Rendered> {
    let cases: Vec<Value> = cases
        .iter()
        .map(|(name, printer, call)| {
            json!({
                "macro": name,
                "keeper": keeper_of_the_variables(name),
                "status": printer.status(),
                "variables": call.variables,
                "params": call.params,
                "rawparams": call.raw_params(),
            })
        })
        .collect();
    let request = json!({"config": file.contents, "cases": cases});

    let mut python = Command::new("python3")
        .args(["-I", "-c", SCRIPT])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    python
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();

    let output = python.wait_with_output().unwrap();

    assert!(output.status.success());

    serde_json::from_slice(&output.stdout).unwrap()
}

fn touch_printers() -> Vec<Printer> {
    let mut carto_hot = Printer::cartesian(235.0, 235.0);
    let mut carto_cold = Printer::cartesian(235.0, 235.0);
    let mut carto_uncal = Printer::cartesian(235.0, 235.0);
    let mut scanner_touch = Printer::cartesian(235.0, 235.0);
    let mut scanner_scan = Printer::cartesian(235.0, 235.0);

    for printer in [&mut carto_hot, &mut carto_cold, &mut carto_uncal] {
        printer.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
        printer
            .extra_settings
            .insert("cartographer".to_owned(), json!({}));
        printer.extra_settings.insert(
            "cartographer touch".to_owned(),
            json!({"unsafe_max_touch_temperature": 150}),
        );
    }

    carto_hot.extras.insert(
        "cartographer".to_owned(),
        json!({"touch": {"current_model": "default"}}),
    );
    carto_hot.tools[0].temperature = 250.0;
    carto_hot.tools[0].target = 250.0;
    carto_cold.extras.insert(
        "cartographer".to_owned(),
        json!({"touch": {"current_model": "default"}}),
    );
    carto_cold.tools[0].temperature = 25.0;
    carto_cold.tools[0].target = 0.0;
    carto_uncal.extras.insert(
        "cartographer".to_owned(),
        json!({"touch": {"current_model": "none"}}),
    );

    scanner_touch.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    scanner_touch.extra_settings.insert(
        "scanner".to_owned(),
        json!({"mode": "touch", "scanner_touch_max_temp": 140}),
    );
    scanner_touch.tools[0].temperature = 180.0;
    scanner_touch.tools[0].target = 220.0;
    scanner_scan.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    scanner_scan.extra_settings.insert(
        "scanner".to_owned(),
        json!({"mode": "scan", "scanner_touch_max_temp": 150}),
    );

    vec![
        carto_hot,
        carto_cold,
        carto_uncal,
        scanner_touch,
        scanner_scan,
    ]
}

fn printers() -> Vec<Printer> {
    let parts = [
        vec![Rect::new([80.0, 80.0], [120.0, 121.5])],
        vec![Rect::new([20.0, 3.0], [60.0, 50.0])],
        vec![Rect::new([1.0, 1.0], [234.0, 150.0])],
        vec![
            Rect::new([-40.0, -40.0], [-20.0, 0.0]),
            Rect::new([10.0, 10.0], [33.3, 44.4]),
        ],
        vec![Rect::new([-300.0, -300.0], [300.0, 300.0])],
    ];
    let mut cold = Printer::cartesian(235.0, 235.0);
    let mut unhomed = Printer::cartesian(235.0, 235.0);
    let mut broken = Printer::cartesian(235.0, 235.0);
    let mut offset = Printer::cartesian(120.0, 120.0);

    cold.tools[0].can_extrude = false;
    unhomed.homed_axes = "xy";
    broken.objects = Some(json!([{"name": "A", "polygon": [["nan", 1.0], [5.0, "inf"]]}]));
    offset.gcode.base = [10.0, -20.0, 0.12, 3.0];

    offset.mesh = Some(MeshSection::rectangular([5.0; 2], [115.0; 2], [5, 4]));
    broken.mesh = Some(MeshSection::rectangular([5.0; 2], [115.0; 2], [5, 5]));

    let mut meshed = Printer::cartesian(235.0, 235.0);
    let mut shifted = Printer::delta(110.0);
    let mut faulty = Printer::cartesian(235.0, 235.0);
    let mut round = Printer::delta(110.0);

    let mut faulty_section = MeshSection::rectangular([5.0; 2], [230.0; 2], [5, 5]);

    faulty_section.adaptive_margin = None;
    faulty_section.faulty = vec![Rect::new([60.0, 60.0], [140.0, 140.0])];
    faulty_section.zero_reference = Some([20.0, 20.0]);

    meshed.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    faulty.mesh = Some(faulty_section);
    round.mesh = Some(MeshSection::round(95.04, 7));
    shifted.mesh.clone_from(&round.mesh);
    shifted.gcode.base = [3.0, -4.0, 0.0, 0.0];

    let mut printers = vec![cold, unhomed, broken, offset];

    printers.extend(touch_printers());

    printers.extend(meshed.paused_in_every_way());

    for bed in [
        Printer::cartesian(235.0, 235.0),
        Printer::cartesian(120.0, 120.0),
        Printer::delta(110.0),
        meshed,
        faulty,
        round,
        shifted,
    ] {
        printers.push(bed.clone());
        printers.extend(parts.iter().map(|parts| bed.clone().with_parts(parts)));
    }

    printers
}

fn calls() -> Vec<Call> {
    let bounds = Rect::new([50.0, 60.0], [90.0, 95.0]);

    vec![
        Call::default(),
        Call::default().measured("plates/benchy.gcode", bounds),
        Call::default().measured("plates/benchy.gcode", Rect::new([60.0; 2], [150.0; 2])),
        Call::default().measured(
            "plates/benchy.gcode",
            Rect::new([80.0, 80.0], [120.0, 121.5]),
        ),
        Call::default()
            .measured("plates/benchy.gcode", Rect::new([20.0; 2], [150.0; 2]))
            .without_tower(bounds),
        Call::with(&[
            ("STYLE", "Blob"),
            ("LENGTH", "80"),
            ("TIP_DISTANCE", "12.5"),
        ]),
        Call::with(&[("LENGTH", "150"), ("HEIGHT", "0.4"), ("RETRACT", "0")]),
        Call::with(&[("FLOW", "nan")]),
        Call::with(&[("MARGIN", "wide")]),
        Call::with(&[("STYLE", "spiral")]),
        Call::with(&[("ONLY_PARK", "1"), ("LENGTH", "60")]),
        Call::with(&[("ONLY_PARK", "1"), ("STYLE", "blob"), ("MARGIN", "-1")]),
        Call::with(&[("TOUCH", "1")]),
        Call::with(&[("TOUCH", "0")]).set("touch_before_mesh", true),
        Call::with(&[("TOUCH", "2")]),
    ]
}

#[test]
fn the_real_jinja2_renders_the_same_gcode() {
    if !is_importable() {
        eprintln!("skipped: python3 cannot import jinja2");
        return;
    }

    let calls = calls();
    let mut cases: Vec<(&str, Printer, Call)> = printers()
        .into_iter()
        .flat_map(|printer| {
            calls.iter().flat_map(move |call| {
                let printer = printer.clone();

                ["TILLER_PURGE", "TILLER_PARK", "TILLER_MESH", "TILLER_TOUCH"]
                    .map(|name| (name, printer.clone(), call.clone()))
            })
        })
        .collect();

    let wait_calls = [
        Call::with(&[("TOOL", "extruder"), ("LIMIT", "148.0")]).set("waiting", 1),
        Call::with(&[("TOOL", "extruder"), ("LIMIT", "148.0")]).set("waiting", 0),
    ];
    let finish_calls = [
        Call::with(&[
            ("TOOL", "extruder"),
            ("LIMIT", "148.0"),
            ("COMMAND", "CARTOGRAPHER_TOUCH_HOME"),
            ("RESTORE", "250.0"),
            ("WAIT", "1"),
        ]),
        Call::with(&[
            ("TOOL", "extruder"),
            ("LIMIT", "148.0"),
            ("COMMAND", "CARTOGRAPHER_TOUCH"),
            ("RESTORE", "-1.0"),
            ("WAIT", "0"),
        ]),
    ];

    for printer in printers().into_iter().take(9) {
        for call in &wait_calls {
            cases.push(("_TILLER_TOUCH_WAIT", printer.clone(), call.clone()));
        }

        for call in &finish_calls {
            cases.push(("_TILLER_TOUCH_FINISH", printer.clone(), call.clone()));
        }
    }

    assert_rendered_alike(PURGE, &cases);
}

pub fn assert_rendered_alike(file: MacroFile, cases: &[(&str, Printer, Call)]) {
    let theirs = render_with_jinja2(file, cases);

    assert_eq!(theirs.len(), cases.len());

    for ((name, printer, call), theirs) in cases.iter().zip(theirs) {
        assert_eq!(
            render_macro(name, printer, call),
            theirs,
            "{name}: {call:?} on {printer:?}"
        );
    }
}
