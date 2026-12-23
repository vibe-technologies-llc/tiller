use std::{fmt::Write as _, time::Duration};

use serde_json::{Value, json};
use tiller_protocol::{StatusTree, objects::JobState};
use tokio::time::timeout;

use crate::files::printer::{Form, PATIENCE, Printer};

const LAYERS: u32 = 6;
const EXCLUDE: &str = "EXCLUDE_OBJECT NAME=FAR_AWAY_STL";
const LONG_ENOUGH: Duration = Duration::from_secs(600);

fn as_cura_writes_it() -> String {
    let mut gcode = format!(
        ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.6.0\nSET_PRINT_STATS_INFO TOTAL_LAYER={LAYERS}\nG28\nM109 S200\nG90\nM83\n;LAYER_COUNT:{LAYERS}\n"
    );

    for layer in 0..LAYERS {
        write!(
            gcode,
            ";LAYER:{layer}\nSET_PRINT_STATS_INFO CURRENT_LAYER={layer}\nG0 F900 Z{:.1}\n",
            f64::from(layer + 1) * 0.2
        )
        .unwrap();

        for (mesh, x) in [("near.stl", 40), ("far away.stl", 140)] {
            write!(
                gcode,
                ";MESH:{mesh}\nG0 F9000 X{x} Y40\n;TYPE:WALL-OUTER\nG1 F1800 X{right} E1\n\
                 G1 Y60 E1\nG1 X{x} E1\nG1 Y40 E1\n",
                right = x + 20
            )
            .unwrap();
        }

        gcode.push_str(";MESH:NONMESH\nG0 X100 Y100\n;TIME_ELAPSED:9.5\n");
    }

    gcode.push_str("G0 X0 Y200\n;End of Gcode\n");
    gcode
}

fn is_at_layer(status: &StatusTree, layer: u32) -> bool {
    status.raw("print_stats").unwrap()["info"]["current_layer"] == layer
}

fn wait_until(printer: &Printer, holds: impl Fn(&StatusTree) -> bool) {
    let is_reached = printer.klipper().advance_until(LONG_ENOUGH, holds).unwrap();

    assert!(
        is_reached,
        "{:?}",
        printer.klipper().status().raw("print_stats")
    );
}

fn exclusion(printer: &Printer) -> Value {
    let status = printer.klipper().status();

    status.raw("exclude_object").unwrap().clone()
}

#[tokio::test]
async fn one_object_of_a_cura_file_without_labels_is_cancelled_and_the_other_printed() {
    let printer = Printer::start_labelling_objects_beside_klipper().await;
    let mut client = printer.connect().await;
    let form = Form::default()
        .field("print", "true")
        .file("two parts.gcode", as_cura_writes_it());

    let uploaded = printer.upload(&form).await.json();
    let announced = client.changed().await;
    let stored = printer.text("gcodes/two parts.gcode");

    assert_eq!(uploaded["print_started"], true);
    assert_eq!(uploaded["item"]["size"], stored.len());
    assert_eq!(announced["item"], uploaded["item"]);

    let klipper = printer.klipper();

    wait_until(&printer, |status| is_at_layer(status, 2));

    assert_eq!(
        exclusion(&printer)["objects"],
        json!([
            {
                "name": "FAR_AWAY_STL",
                "center": [150.0, 50.0],
                "polygon": [[160, 40], [160, 60], [140, 60], [140, 40]]
            },
            {
                "name": "NEAR_STL",
                "center": [50.0, 50.0],
                "polygon": [[60, 40], [60, 60], [40, 60], [40, 40]]
            }
        ])
    );

    client
        .send("printer.gcode.script", json!({"script": EXCLUDE}))
        .await;
    timeout(
        PATIENCE,
        klipper.until(|klipper| klipper.scripts().iter().any(|script| script == EXCLUDE)),
    )
    .await
    .unwrap();
    wait_until(&printer, |status| is_at_layer(status, 4));

    assert_eq!(
        exclusion(&printer)["excluded_objects"],
        json!(["FAR_AWAY_STL"])
    );

    let mut furthest = 0.0;

    while is_at_layer(&klipper.status(), 4) {
        let status = klipper.status();
        let x = status.raw("toolhead").unwrap()["position"][0]
            .as_f64()
            .unwrap();

        furthest = f64::max(furthest, x);
        klipper.advance(Duration::from_millis(250)).unwrap();
    }

    assert!((60.0..=100.0).contains(&furthest), "{furthest}");

    wait_until(&printer, |status| {
        status.raw("print_stats").unwrap()["state"] == "complete"
    });
    printer.sees_job(JobState::Complete).await;

    assert_eq!(exclusion(&printer)["current_object"], Value::Null);
}

#[tokio::test]
async fn an_upload_stays_as_it_came_unless_the_owner_asked_for_labels() {
    let printer = Printer::start().await;
    let gcode = as_cura_writes_it();

    printer
        .upload(&Form::default().file("a.gcode", &gcode))
        .await;

    assert_eq!(printer.text("gcodes/a.gcode"), gcode);
}
