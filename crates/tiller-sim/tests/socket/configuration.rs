use serde_json::{Value, json};
use tiller_protocol::KlippyState;

use crate::client::{Bench, Client};

const PART: &str = "EXCLUDE_OBJECT_DEFINE NAME=part CENTER=125,140 \
                    POLYGON=[[100,90],[150,90],[150,190],[100,190]]";

fn object(bench: &Bench, name: &str) -> Value {
    bench.simulator.status().raw(name).cloned().unwrap()
}

async fn run(bench: &Bench, client: &mut Client, script: &str) -> Result<Value, String> {
    let id = client.run(script).await;

    bench.advance(400.0);
    client.reply(id).await
}

async fn save_config(bench: &Bench, client: &mut Client) -> Client {
    client.run("SAVE_CONFIG").await;
    bench.advance(10.0);

    let mut again = bench.connect().await;

    let info = again.call("info", json!({})).await.unwrap();

    assert!(client.is_hung_up().await);
    assert_eq!(info["state"], json!(KlippyState::Ready));

    again
}

#[tokio::test]
async fn saving_the_configuration_restarts_klipper_and_keeps_the_mesh() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE PROFILE=pei")
        .await
        .unwrap();

    let probed = object(&bench, "bed_mesh")["profiles"]["pei"].clone();

    assert_eq!(object(&bench, "configfile")["save_config_pending"], true);

    let mut client = save_config(&bench, &mut client).await;

    let config = object(&bench, "configfile");
    let written = &config["config"]["bed_mesh pei"];

    assert_eq!(config["save_config_pending"], false);
    assert_eq!(config["save_config_pending_items"], json!({}));
    assert_eq!(object(&bench, "bed_mesh")["profiles"]["pei"], probed);
    assert_eq!(
        config["settings"]["bed_mesh pei"]["points"],
        probed["points"]
    );
    assert_eq!(config["settings"]["bed_mesh pei"]["version"], 1);
    assert_eq!(written["x_count"], "5");
    assert!(written["points"].as_str().unwrap().starts_with("\n  "));

    client.script("BED_MESH_PROFILE REMOVE=pei").await.unwrap();

    let pending = object(&bench, "configfile");

    assert_eq!(pending["save_config_pending"], true);
    assert_eq!(
        pending["save_config_pending_items"],
        json!({"bed_mesh pei": null})
    );

    save_config(&bench, &mut client).await;

    assert!(object(&bench, "bed_mesh")["profiles"]["pei"].is_null());
    assert!(object(&bench, "configfile")["config"]["bed_mesh pei"].is_null());
}

#[tokio::test]
async fn what_was_not_saved_is_gone_after_a_restart() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE PROFILE=pei")
        .await
        .unwrap();
    client.run("RESTART").await;
    bench.advance(10.0);

    assert!(object(&bench, "bed_mesh")["profiles"]["pei"].is_null());
    assert_eq!(object(&bench, "configfile")["save_config_pending"], false);
}

#[tokio::test]
async fn with_no_saved_section_left_there_is_nothing_to_write() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .script("BED_MESH_PROFILE REMOVE=default\nSAVE_CONFIG")
        .await
        .unwrap();
    bench.advance(10.0);

    assert_eq!(
        client.call("info", json!({})).await.unwrap()["state"],
        "ready"
    );
    assert_eq!(object(&bench, "configfile")["save_config_pending"], true);
}

#[tokio::test]
async fn a_configuration_that_cannot_be_written_is_refused_and_stays_pending() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .script("BED_MESH_PROFILE REMOVE=default")
        .await
        .unwrap();
    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE PROFILE=pei")
        .await
        .unwrap();
    bench.simulator.protect_config().unwrap();

    assert_eq!(
        client.script("SAVE_CONFIG").await,
        Err("Unable to write config file during SAVE_CONFIG".to_owned())
    );

    bench.advance(10.0);

    assert_eq!(object(&bench, "webhooks")["state"], "ready");
    assert_eq!(object(&bench, "configfile")["save_config_pending"], true);
}

#[tokio::test]
async fn a_dent_in_the_bed_is_found_by_the_next_mesh() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let front_left = |bench: &Bench| {
        object(bench, "bed_mesh")["probed_matrix"][0][0]
            .as_f64()
            .unwrap()
    };

    let before = front_left(&bench);

    bench.simulator.dent_the_bed([15.0, 15.0], 0.25).unwrap();

    assert!((front_left(&bench) - before).abs() < f64::EPSILON);

    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE")
        .await
        .unwrap();

    assert!(front_left(&bench) < before - 0.2);
}

#[tokio::test]
async fn an_adaptive_mesh_probes_only_around_the_objects() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    client.script(PART).await.unwrap();
    run(
        &bench,
        &mut client,
        "G28\nBED_MESH_CALIBRATE ADAPTIVE=1 ADAPTIVE_MARGIN=5",
    )
    .await
    .unwrap();

    let output = client.output().await;
    let mesh = object(&bench, "bed_mesh");
    let probes = output
        .iter()
        .filter(|line| line.starts_with("// probe: at"));

    assert_eq!(probes.count(), 9);
    assert_eq!(
        output
            .iter()
            .filter(|line| !line.starts_with("// probe: at"))
            .collect::<Vec<_>>(),
        [
            "// Found 1 objects",
            "// Original mesh bounds: ((15.0, 15.0),(220.0, 220.0))",
            "// Original probe count: (5,5)",
            "// Adapted mesh bounds: ([95.0, 85.0],[155.0, 195.0])",
            "// Ratio: (0.2926829268292683, 0.5365853658536586)",
            "// Adapted probe count: (3,3)",
            "// Mesh Bed Leveling Complete",
        ]
    );
    assert!(
        mesh["profile_name"]
            .as_str()
            .unwrap()
            .starts_with("adaptive-")
    );
    assert_eq!(mesh["mesh_min"], json!([95.0, 85.0]));
    assert_eq!(mesh["mesh_max"], json!([155.0, 195.0]));
    assert_eq!(mesh["probed_matrix"].as_array().unwrap().len(), 3);
    assert_eq!(mesh["mesh_matrix"].as_array().unwrap().len(), 7);
    assert_eq!(object(&bench, "configfile")["save_config_pending"], false);

    client.script("BED_MESH_PROFILE SAVE=plate").await.unwrap();

    let saved = object(&bench, "bed_mesh")["profiles"]["plate"]["mesh_params"].clone();

    assert_eq!(saved["x_count"], 3);
    assert_eq!(saved["min_x"], 95.0);
    assert_eq!(saved["algo"], "lagrange");
}

#[tokio::test]
async fn an_adaptive_mesh_without_objects_is_the_whole_bed() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE ADAPTIVE=1")
        .await
        .unwrap();

    let mesh = object(&bench, "bed_mesh");

    assert_eq!(mesh["profile_name"], "default");
    assert_eq!(mesh["mesh_max"], json!([220.0, 220.0]));
    assert_eq!(mesh["probed_matrix"].as_array().unwrap().len(), 5);
}

#[tokio::test]
async fn an_area_too_small_to_probe_is_refused() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let speck = "EXCLUDE_OBJECT_DEFINE NAME=speck POLYGON=[[100,100],[101,101]]";

    client.script(speck).await.unwrap();

    assert_eq!(
        client.script("BED_MESH_CALIBRATE ADAPTIVE=1").await,
        Err("bed_mesh: min/max points too close together".to_owned())
    );
    assert_eq!(object(&bench, "bed_mesh")["profile_name"], "");
}

#[tokio::test]
async fn an_object_without_an_outline_brings_klipper_down() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .script("EXCLUDE_OBJECT_DEFINE NAME=ghost CENTER=1,1")
        .await
        .unwrap();

    assert_eq!(
        client.script("BED_MESH_CALIBRATE ADAPTIVE=1").await,
        Err("Internal error on command:\"BED_MESH_CALIBRATE\"".to_owned())
    );
    assert_eq!(object(&bench, "webhooks")["state"], "shutdown");
}

#[tokio::test]
async fn a_mesh_over_a_chosen_area_covers_it_with_the_points_asked_for() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    run(
        &bench,
        &mut client,
        "G28\nBED_MESH_CALIBRATE PROFILE=part MESH_MIN=40,50.5 MESH_MAX=100,130.5 PROBE_COUNT=4,6",
    )
    .await
    .unwrap();

    let output = client.output().await;
    let mesh = object(&bench, "bed_mesh");
    let probes: Vec<&String> = output
        .iter()
        .filter(|line| line.starts_with("// probe: at"))
        .collect();
    let rows = mesh["probed_matrix"].as_array().unwrap();

    assert_eq!(probes.len(), 24);
    assert!(probes[0].starts_with("// probe: at 40.000,50.500 "));
    assert!(probes[23].starts_with("// probe: at 40.000,130.500 "));

    assert_eq!(mesh["profile_name"], "part");
    assert_eq!(mesh["mesh_min"], json!([40.0, 50.5]));
    assert_eq!(mesh["mesh_max"], json!([100.0, 130.5]));
    assert_eq!(rows.len(), 6);
    assert!(rows.iter().all(|row| row.as_array().unwrap().len() == 4));
}

#[tokio::test]
async fn one_probe_count_is_meant_for_both_axes_and_only_for_that_mesh() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    run(&bench, &mut client, "G28\nBED_MESH_CALIBRATE PROBE_COUNT=3")
        .await
        .unwrap();

    let coarse = object(&bench, "bed_mesh");

    run(&bench, &mut client, "BED_MESH_CALIBRATE")
        .await
        .unwrap();

    let usual = object(&bench, "bed_mesh");

    assert_eq!(coarse["probed_matrix"].as_array().unwrap().len(), 3);
    assert_eq!(coarse["mesh_max"], json!([220.0, 220.0]));
    assert_eq!(usual["probed_matrix"].as_array().unwrap().len(), 5);
}

#[tokio::test]
async fn an_adaptive_mesh_takes_its_points_from_the_count_asked_for_and_its_area_from_the_objects()
{
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.script(PART).await.unwrap();
    run(
        &bench,
        &mut client,
        "G28\nBED_MESH_CALIBRATE ADAPTIVE=1 MESH_MIN=20,20 MESH_MAX=60,60 PROBE_COUNT=10",
    )
    .await
    .unwrap();

    let mesh = object(&bench, "bed_mesh");
    let rows = mesh["probed_matrix"].as_array().unwrap();

    assert_eq!(mesh["mesh_min"], json!([100.0, 90.0]));
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_wrong_mesh_area_is_refused_in_klippers_words() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let refusals = [
        ("MESH_MIN=40", "Unable to parse parameter 'MESH_MIN'"),
        ("MESH_MIN=1,2,3", "Unable to parse parameter 'MESH_MIN'"),
        ("MESH_MAX=a,b", "Unable to parse parameter 'MESH_MAX'"),
        ("PROBE_COUNT=", "Unable to parse parameter 'PROBE_COUNT'"),
        ("PROBE_COUNT=4.5", "Unable to parse parameter 'PROBE_COUNT'"),
        (
            "PROBE_COUNT=5,5,5",
            "Unable to parse parameter 'PROBE_COUNT'",
        ),
        (
            "PROBE_COUNT=5,2",
            "Parameter 'PROBE_COUNT' must have a minimum of 3",
        ),
        (
            "PROBE_COUNT=3,7",
            "bed_mesh: invalid probe_count option when using bicubic interpolation.  Combination \
             of 3 points on one axis with more than 6 on another is not permitted. Configured \
             Probe Count: 3, 7",
        ),
        (
            "MESH_MIN=100,100 MESH_MAX=90,150",
            "bed_mesh: min/max points too close together",
        ),
    ];

    client
        .script("BED_MESH_PROFILE LOAD=default")
        .await
        .unwrap();

    for (parameters, words) in refusals {
        assert_eq!(
            client
                .script(&format!("BED_MESH_CALIBRATE {parameters}"))
                .await,
            Err(words.to_owned()),
            "{parameters}"
        );
        assert_eq!(object(&bench, "bed_mesh")["profile_name"], "");
        assert_eq!(object(&bench, "webhooks")["state"], "ready");
    }
}

#[tokio::test]
async fn a_mesh_reaching_past_the_bed_is_refused_at_the_point_out_there() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let refused = run(
        &bench,
        &mut client,
        "G28\nBED_MESH_CALIBRATE MESH_MIN=100,100 MESH_MAX=300,200 PROBE_COUNT=3",
    )
    .await
    .unwrap_err();

    assert!(
        refused.starts_with("Move out of range: 300.000 100.000"),
        "{refused}"
    );
}

#[tokio::test]
async fn an_included_macro_is_there_after_the_next_start_with_its_variables() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let config = "[gcode_macro PRIME]\ndescription: Prime it\nvariable_file: ''\n\
                  variable_area: [0.0, 1.5]\ngcode:\n  {% set area = 1 %}\n  G28\n";
    let set_the_file = "SET_GCODE_VARIABLE MACRO=PRIME VARIABLE=file VALUE=\"'a\\\\x23b'\"";

    bench.simulator.include(config).unwrap();

    assert_eq!(
        client.script(set_the_file).await.unwrap_err(),
        "The value 'PRIME' is not valid for MACRO. Options: \
         'START_PRINT', 'END_PRINT', 'LOAD_FILAMENT', 'CALL_REMOTE_METHOD'"
    );

    client.run("RESTART").await;
    bench.advance(10.0);

    let mut again = bench.connect().await;

    let help = again.call("gcode/help", json!({})).await.unwrap();

    again.script(set_the_file).await.unwrap();
    again.script("PRIME").await.unwrap();

    assert_eq!(help["PRIME"], "Prime it");
    assert_eq!(
        object(&bench, "gcode_macro PRIME"),
        json!({"file": "a#b", "area": [0.0, 1.5]})
    );
    assert_eq!(
        object(&bench, "configfile")["settings"]["gcode_macro prime"]["variable_file"],
        "''"
    );
}

#[tokio::test]
async fn only_macros_with_literal_variables_can_be_included() {
    let bench = Bench::ready();

    for (config, words) in [
        ("[fan]\npin: PA8\n", "not [fan]"),
        ("pin: PA8\n", "before the first section"),
        ("[gcode_macro A]\ngcode\n", "without a value"),
        ("[gcode_macro A]\nvariable_b: PLA\n", "no literal"),
    ] {
        let refusal = bench.simulator.include(config).unwrap_err().to_string();

        assert!(refusal.contains(words), "{refusal}");
    }
}

#[tokio::test]
async fn an_offset_applied_to_the_endstop_is_part_of_it_once_the_configuration_is_saved() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let endstop = |bench: &Bench| {
        object(bench, "configfile")["settings"]["stepper_z"]["position_endstop"].clone()
    };

    client.script("Z_OFFSET_APPLY_ENDSTOP").await.unwrap();

    assert_eq!(object(&bench, "configfile")["save_config_pending"], false);

    client
        .script("SET_GCODE_OFFSET Z=-0.05\nZ_OFFSET_APPLY_ENDSTOP")
        .await
        .unwrap();

    assert_eq!(
        object(&bench, "configfile")["save_config_pending_items"],
        json!({"stepper_z": {"position_endstop": "0.050"}})
    );
    assert_eq!(endstop(&bench), 0.0);

    let mut client = save_config(&bench, &mut client).await;

    assert_eq!(endstop(&bench), 0.05);
    assert_eq!(object(&bench, "gcode_move")["homing_origin"][2], 0.0);

    run(&bench, &mut client, "G28 Z").await.unwrap();

    assert_eq!(object(&bench, "toolhead")["position"][2], 0.05);
}
