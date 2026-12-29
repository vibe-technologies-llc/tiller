use serde_json::{Value, json};
use tiller_sim::Arrival;

use crate::client::{Bench, Client};

async fn listen(bench: &Bench) -> Client {
    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    client
}

fn probe_status(bench: &Bench) -> Value {
    bench
        .simulator
        .status()
        .raw("manual_probe")
        .cloned()
        .unwrap_or(Value::Null)
}

async fn home(bench: &Bench, client: &mut Client) {
    let homing = client.run("G28").await;

    bench.advance(20.0);
    client.reply(homing).await.unwrap();
}

#[tokio::test]
async fn manual_probe_tracks_status_words_and_bisection_to_accept() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    assert_eq!(
        probe_status(&bench),
        json!({
            "is_active": false,
            "z_position": null,
            "z_position_lower": null,
            "z_position_upper": null
        })
    );

    home(&bench, &mut client).await;
    client.script("G1 Z5 F600").await.unwrap();
    bench.advance(5.0);
    client.output().await;

    client.script("MANUAL_PROBE").await.unwrap();

    assert_eq!(
        client.output().await,
        [
            "// Starting manual Z probe. Use TESTZ to adjust position.\n// Finish with ACCEPT or ABORT command.",
            "// Z position: ?????? --> 5.000 <-- ??????"
        ]
    );
    assert_eq!(
        probe_status(&bench),
        json!({
            "is_active": true,
            "z_position": 5.0,
            "z_position_lower": null,
            "z_position_upper": null
        })
    );

    client.script("TESTZ Z=-1").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// Z position: ?????? --> 4.000 <-- 5.000"]
    );
    assert_eq!(
        probe_status(&bench),
        json!({
            "is_active": true,
            "z_position": 4.0,
            "z_position_lower": null,
            "z_position_upper": 5.0
        })
    );

    client.script("TESTZ Z=-").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// Z position: ?????? --> 3.800 <-- 4.000"]
    );

    client.script("TESTZ Z=+").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// Z position: 3.800 --> 3.900 <-- 4.000"]
    );
    assert_eq!(
        probe_status(&bench),
        json!({
            "is_active": true,
            "z_position": 3.9,
            "z_position_lower": 3.8,
            "z_position_upper": 4.0
        })
    );

    client.script("TESTZ Z=++").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// Z position: 3.900 --> 4.000 <-- 5.000"]
    );

    client.script("TESTZ Z=--").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// Z position: 3.800 --> 3.900 <-- 4.000"]
    );

    client.script("ACCEPT").await.unwrap();

    assert_eq!(client.output().await, ["// Z position is 3.900"]);
    assert_eq!(
        probe_status(&bench),
        json!({
            "is_active": false,
            "z_position": null,
            "z_position_lower": null,
            "z_position_upper": null
        })
    );
}

#[tokio::test]
async fn manual_probe_refusals_and_failures_match_klipper() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    for command in ["TESTZ Z=-0.1", "ACCEPT", "NEXT", "ABORT"] {
        client.script(command).await.unwrap();

        let name = command.split_whitespace().next().unwrap();

        assert_eq!(
            client.output().await,
            [format!("// Unknown command:\"{name}\"")]
        );
    }

    client.script("MANUAL_PROBE").await.unwrap();
    client.output().await;

    let already = client.script("MANUAL_PROBE").await.unwrap_err();

    assert_eq!(
        already,
        "Already in a manual Z probe. Use ABORT to abort it."
    );

    let missing = client.script("TESTZ").await.unwrap_err();

    assert_eq!(missing, "Error on 'TESTZ': missing Z");

    let unparsable = client.script("TESTZ Z=abc").await.unwrap_err();

    assert_eq!(unparsable, "Error on 'TESTZ Z=abc': unable to parse abc");

    let not_homed = client.script("TESTZ Z=-0.1").await.unwrap_err();

    assert!(not_homed.starts_with("Must home axis first:"));
    assert_eq!(probe_status(&bench)["is_active"], json!(false));

    home(&bench, &mut client).await;
    client.script("G1 Z1 F600").await.unwrap();
    bench.advance(5.0);
    client.script("MANUAL_PROBE").await.unwrap();
    client.output().await;

    client.script("ACCEPT").await.unwrap();

    assert_eq!(
        client.output().await,
        [
            "// Manual probe failed! Use TESTZ commands to position the\n\
             // nozzle prior to running ACCEPT."
        ]
    );
    assert_eq!(probe_status(&bench)["is_active"], json!(false));

    client.script("MANUAL_PROBE").await.unwrap();
    client.output().await;

    let out_of_range = client.script("TESTZ Z=-10").await.unwrap_err();

    assert!(out_of_range.starts_with("Move out of range:"));
    assert_eq!(probe_status(&bench)["is_active"], json!(false));

    client.script("MANUAL_PROBE").await.unwrap();
    client.output().await;
    client.script("ABORT").await.unwrap();

    assert_eq!(client.output().await, Vec::<String>::new());
    assert_eq!(probe_status(&bench)["is_active"], json!(false));
}

#[tokio::test]
async fn a_printer_without_a_probe_calibrates_a_bed_mesh_point_by_point() {
    let bench = Bench::ready();

    bench.simulator.without_probe().unwrap();
    bench.simulator.vanish().unwrap();
    bench.simulator.come_back(Arrival::Ready).unwrap();

    let mut client = listen(&bench).await;

    let listed = client.call("objects/list", json!({})).await.unwrap();
    let objects: Vec<&str> = listed["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();

    assert!(!objects.contains(&"probe"));
    assert!(objects.contains(&"manual_probe"));
    assert!(
        bench.simulator.status().raw("configfile").unwrap()["settings"]
            .get("probe")
            .is_none()
    );

    home(&bench, &mut client).await;
    client.output().await;

    client
        .script("BED_MESH_CALIBRATE PROBE_COUNT=3,3 PROFILE=by_hand")
        .await
        .unwrap();

    assert_eq!(probe_status(&bench)["is_active"], json!(true));
    assert_eq!(probe_status(&bench)["z_position"], json!(5.0));

    let accepted = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9];

    for (index, target) in accepted.iter().enumerate() {
        let delta = target - 5.0;

        client.script(&format!("TESTZ Z={delta:.3}")).await.unwrap();

        let z = probe_status(&bench)["z_position"].as_f64().unwrap();

        assert!((z - *target).abs() < 1e-6);

        let finish = if index % 2 == 0 { "ACCEPT" } else { "NEXT" };

        client.script(finish).await.unwrap();
    }

    assert_eq!(probe_status(&bench)["is_active"], json!(false));

    let output = client.output().await;

    assert!(
        output
            .iter()
            .any(|line| line == "// Mesh Bed Leveling Complete")
    );

    let mesh = bench.simulator.status().raw("bed_mesh").cloned().unwrap();

    assert_eq!(mesh["profile_name"], json!("by_hand"));
    assert_eq!(
        mesh["probed_matrix"],
        json!([[0.1, 0.2, 0.3], [0.6, 0.5, 0.4], [0.7, 0.8, 0.9]])
    );

    client
        .script("BED_MESH_CALIBRATE PROBE_COUNT=3,3 PROFILE=aborted")
        .await
        .unwrap();

    assert_eq!(probe_status(&bench)["is_active"], json!(true));

    client.script("ABORT").await.unwrap();

    assert_eq!(probe_status(&bench)["is_active"], json!(false));
    assert_eq!(
        bench.simulator.status().raw("bed_mesh").unwrap()["profile_name"],
        json!("")
    );
}
