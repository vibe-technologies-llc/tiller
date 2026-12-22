use std::{
    io::Write as _,
    process::{Command, Stdio},
};

use serde_json::{Value, json};
use tiller_macros::PURGE;

use crate::{
    printer::{Call, Printer, Rect},
    render::{Rendered, render},
};

const SCRIPT: &str = include_str!("render.py");

fn is_importable() -> bool {
    Command::new("python3")
        .args(["-I", "-c", "import jinja2"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn render_with_jinja2(cases: &[(Printer, Call)]) -> Vec<Rendered> {
    let cases: Vec<Value> = cases
        .iter()
        .map(|(printer, call)| {
            json!({
                "status": printer.status(),
                "variables": call.variables,
                "params": call.params,
            })
        })
        .collect();
    let request = json!({"config": PURGE.contents, "cases": cases});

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

    let mut printers = vec![cold, unhomed, broken, offset];

    for bed in [
        Printer::cartesian(235.0, 235.0),
        Printer::cartesian(120.0, 120.0),
        Printer::delta(110.0),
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
        Call::with(&[
            ("STYLE", "Blob"),
            ("LENGTH", "80"),
            ("TIP_DISTANCE", "12.5"),
        ]),
        Call::with(&[("LENGTH", "150"), ("HEIGHT", "0.4"), ("RETRACT", "0")]),
        Call::with(&[("FLOW", "nan")]),
        Call::with(&[("MARGIN", "wide")]),
        Call::with(&[("STYLE", "spiral")]),
    ]
}

#[test]
fn the_real_jinja2_renders_the_same_gcode() {
    if !is_importable() {
        eprintln!("skipped: python3 cannot import jinja2");
        return;
    }

    let calls = calls();
    let cases: Vec<(Printer, Call)> = printers()
        .into_iter()
        .flat_map(|printer| {
            calls
                .iter()
                .map(move |call| (printer.clone(), call.clone()))
        })
        .collect();

    let theirs = render_with_jinja2(&cases);

    assert_eq!(theirs.len(), cases.len());

    for ((printer, call), theirs) in cases.iter().zip(theirs) {
        assert_eq!(render(printer, call), theirs, "{call:?} on {printer:?}");
    }
}
