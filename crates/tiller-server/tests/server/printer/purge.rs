use serde_json::{Value, json};
use tiller_config::{Config, PurgeStyle};
use tiller_macros::{PURGE, PURGE_OBJECT};
use tiller_protocol::{
    KlippyState,
    objects::{EXTRUDER, JobState, PRINT_STATS},
};
use tiller_server::Limits;
use tiller_sim::Arrival;

use crate::printer::bench::{Bench, Client, SCRIPT};

const START: &str = "printer.print.start";

const UNLABELLED: &str = "G28\nM83\n;LAYER_CHANGE\nG1 Z0.2\nG1 X80.5 Y70\nG1 X120 Y70 E1\n\
                          G1 X120 Y110.25 E1\n;LAYER_CHANGE\nG1 Z0.4\nG1 X0 Y0 E1\n";
const LABELLED_BESIDE_A_TOWER: &str = "\
    EXCLUDE_OBJECT_DEFINE NAME=A POLYGON=[[80,70],[120,70],[120,110]]\nG28\nM83\n;LAYER_CHANGE\n\
    G1 Z0.2\n;TYPE:Prime tower\nG1 X150 Y20\nG1 X170 Y20 E1\nG1 X170 Y40.5 E1\n\
    EXCLUDE_OBJECT_START NAME=A\n;TYPE:Outer wall\nG1 X80.5 Y70.5\nG1 X119 Y70.5 E1\n\
    EXCLUDE_OBJECT_END NAME=A\n;LAYER_CHANGE\nG1 Z0.4\nG1 X0 Y0 E1\n";
const DRAWING_NOTHING: &str = "G28\nG1 X200 F300\nG1 X0\n";

fn configured(config: &mut Config) {
    config.purge.style = PurgeStyle::Blob;
    config.purge.margin_mm = 7.5;
}

async fn beside(macros: &str) -> (Bench, Client) {
    let bench = Bench::start_configured(configured, Arrival::Ready, Limits::default()).await;

    bench.reaches(KlippyState::Ready).await;
    bench.include_macros(macros).await;

    let client = bench.connect().await;

    (bench, client)
}

async fn put(bench: &Bench, client: &mut Client, name: &str, gcode: &str) {
    bench.write_gcode(name, gcode);
    client
        .ask("server.files.metadata", json!({"filename": name}))
        .await
        .unwrap();
}

async fn start(client: &mut Client, name: &str) {
    assert_eq!(
        client.ask(START, json!({"filename": name})).await,
        Ok(json!("ok")),
        "{name:?}"
    );
}

fn variables(bench: &Bench) -> Value {
    bench.simulator.status().raw(PURGE_OBJECT).unwrap().clone()
}

fn printed_file(bench: &Bench) -> Value {
    bench.simulator.status().raw(PRINT_STATS).unwrap()["filename"].clone()
}

#[tokio::test]
async fn an_unlabelled_file_leaves_its_bounds_and_the_settings_in_the_macro_before_it_starts() {
    let (bench, mut client) = beside(PURGE.contents).await;

    put(&bench, &mut client, "parts/cube.gcode", UNLABELLED).await;
    put(&bench, &mut client, "other.gcode", UNLABELLED).await;
    start(&mut client, "parts/cube.gcode").await;

    let handed_over = variables(&bench);

    assert_eq!(
        handed_over,
        json!({
            "style": "blob",
            "length_mm": 30.0,
            "flow_mm3_per_s": 12.0,
            "height_mm": 0.8,
            "margin_mm": 7.5,
            "bed_margin_mm": 5.0,
            "tip_distance_mm": 0.0,
            "retract_mm": 0.5,
            "touch_before_mesh": false,
            "bounds_file": "parts/cube.gcode",
            "bounds_file_size": UNLABELLED.len(),
            "bounds_minimum": [80.5, 70.0],
            "bounds_maximum": [120.0, 110.25],
            "bounds_minimum_without_tower": [],
            "bounds_maximum_without_tower": []
        })
    );
    assert_eq!(printed_file(&bench), handed_over["bounds_file"]);
    assert_eq!(
        bench.simulator.scripts().last().unwrap(),
        "SDCARD_PRINT_FILE FILENAME=\"parts/cube.gcode\""
    );

    let refused = client.ask(START, json!({"filename": "other.gcode"})).await;

    assert_eq!(refused.unwrap_err().0, 400);
    assert_eq!(variables(&bench), handed_over);

    let kept = client.ask("server.gcode_store", json!({})).await.unwrap();

    assert!(!kept.to_string().contains("SET_GCODE_VARIABLE"), "{kept}");
}

#[tokio::test]
async fn a_prime_tower_beside_labelled_parts_is_handed_over_with_and_without_it() {
    let (bench, mut client) = beside(PURGE.contents).await;

    put(&bench, &mut client, "two.gcode", LABELLED_BESIDE_A_TOWER).await;
    start(&mut client, "two.gcode").await;

    let handed_over = variables(&bench);

    assert_eq!(handed_over["bounds_file"], "two.gcode");
    assert_eq!(handed_over["bounds_minimum"], json!([80.0, 20.0]));
    assert_eq!(handed_over["bounds_maximum"], json!([170.0, 110.0]));
    assert_eq!(
        handed_over["bounds_minimum_without_tower"],
        json!([80.0, 70.0])
    );
    assert_eq!(
        handed_over["bounds_maximum_without_tower"],
        json!([120.0, 110.0])
    );
}

#[tokio::test]
async fn a_print_starts_where_the_macro_is_not_installed() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(&bench, &mut client, "cube.gcode", UNLABELLED).await;
    start(&mut client, "cube.gcode").await;

    assert_eq!(printed_file(&bench), "cube.gcode");
    assert_eq!(
        bench.simulator.scripts(),
        ["SDCARD_PRINT_FILE FILENAME=\"cube.gcode\""]
    );
}

#[tokio::test]
async fn a_copy_of_the_macro_without_a_place_for_the_bounds_still_takes_the_settings() {
    let older = PURGE
        .contents
        .replace("variable_bounds_file_size: 0\n", "")
        .replace("variable_retract_mm: 0.5\n", "");
    let (bench, mut client) = beside(&older).await;

    put(&bench, &mut client, "cube.gcode", UNLABELLED).await;
    start(&mut client, "cube.gcode").await;

    let handed_over = variables(&bench);

    assert_eq!(printed_file(&bench), "cube.gcode");
    assert_eq!(handed_over["bounds_file"], "");
    assert_eq!(handed_over["margin_mm"], 7.5);
}

#[tokio::test]
async fn a_file_without_bounds_starts_and_the_ones_before_it_are_forgotten() {
    let (bench, mut client) = beside(PURGE.contents).await;

    put(&bench, &mut client, "cube.gcode", UNLABELLED).await;
    put(&bench, &mut client, "moves.gcode", DRAWING_NOTHING).await;
    start(&mut client, "cube.gcode").await;

    assert_eq!(variables(&bench)["bounds_file"], "cube.gcode");

    bench.advance(1.0);
    bench.sees_job(JobState::Printing).await;

    let cancelling = client
        .call_until_klipper_has_it("printer.print.cancel")
        .await;

    bench.advance(60.0);

    assert_eq!(client.reply_to(cancelling).await, Ok(json!("ok")));

    bench.sees_job(JobState::Cancelled).await;
    start(&mut client, "moves.gcode").await;

    assert_eq!(variables(&bench)["bounds_file"], "");
    assert_eq!(printed_file(&bench), "moves.gcode");
}

#[tokio::test]
async fn no_name_breaks_the_print_or_becomes_a_command() {
    for name in [
        "it's # a \"*99\".gcode",
        "\"; M112 ;\".gcode",
        "a' VARIABLE='style.gcode",
        "$(reboot) %s {x}.gcode",
        "Żółć 部品 😀.gcode",
        " leading.gcode",
    ] {
        let (bench, mut client) = beside(PURGE.contents).await;

        put(&bench, &mut client, name, UNLABELLED).await;
        start(&mut client, name).await;

        assert_eq!(printed_file(&bench), name);
        assert_eq!(variables(&bench)["bounds_file"], name);
        assert_eq!(variables(&bench)["style"], "blob");
        assert_eq!(bench.simulator.scripts().len(), 2);
    }
}

#[tokio::test]
async fn an_emergency_stop_does_not_wait_for_what_is_handed_over() {
    let (bench, mut client) = beside(PURGE.contents).await;

    put(&bench, &mut client, "cube.gcode", UNLABELLED).await;

    client.call(SCRIPT, json!({"script": "M109 S200"})).await;
    bench
        .simulator_shows("the heating", |simulator| {
            simulator.status().raw(EXTRUDER).unwrap()["target"] == 200.0
        })
        .await;
    client.call(START, json!({"filename": "cube.gcode"})).await;
    bench
        .simulator_shows("the start behind it", |simulator| {
            simulator.scripts().len() == 3
        })
        .await;

    assert_eq!(variables(&bench)["bounds_file"], "");

    client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    bench.advance(0.25);
    bench.reaches(KlippyState::Shutdown).await;

    assert_eq!(variables(&bench)["bounds_file"], "");
}
