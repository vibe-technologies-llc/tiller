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
