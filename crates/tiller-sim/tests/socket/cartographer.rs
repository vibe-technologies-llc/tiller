use serde_json::{Value, json};
use tiller_protocol::KlippyState;
use tiller_sim::Arrival;

use crate::client::{Bench, Client};

async fn start_cartographer() -> (Bench, Client) {
    let bench = Bench::ready();

    bench.simulator.with_cartographer().unwrap();
    bench.simulator.vanish().unwrap();
    bench.simulator.come_back(Arrival::Ready).unwrap();

    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    (bench, client)
}

fn object(bench: &Bench, name: &str) -> Value {
    bench
        .simulator
        .status()
        .raw(name)
        .cloned()
        .unwrap_or(Value::Null)
}

async fn run(bench: &Bench, client: &mut Client, script: &str) -> Result<Value, String> {
    let id = client.run(script).await;

    bench.advance(30.0);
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
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    again
}

async fn complete_scan_by_hand(bench: &Bench, client: &mut Client, model: &str) {
    client
        .script(&format!(
            "CARTOGRAPHER_SCAN_CALIBRATE MODEL={model} METHOD=manual"
        ))
        .await
        .unwrap();
    client.script("TESTZ Z=-0.5").await.unwrap();
    run(bench, client, "ACCEPT").await.unwrap();
}

#[tokio::test]
async fn cartographer_status_config_and_homing_rules_match_plugin() {
    let (bench, mut client) = start_cartographer().await;

    assert_eq!(
        object(&bench, "cartographer"),
        json!({
            "scan": {"current_model": "none", "models": "", "last_z_result": null},
            "touch": {"current_model": "none", "models": "", "last_z_result": null},
            "mcu": {"last_sample": null, "constants": null}
        })
    );

    let settings = object(&bench, "configfile")["settings"].clone();

    assert_eq!(
        settings["cartographer touch"]["unsafe_max_touch_temperature"],
        json!(150)
    );
    assert_eq!(
        settings["bed_mesh"]["zero_reference_position"],
        json!([117.5, 117.5])
    );

    let help = client.call("gcode/help", json!({})).await.unwrap();

    assert!(help.get("CARTOGRAPHER_SCAN_CALIBRATE").is_some());
    assert!(help.get("CARTOGRAPHER_TOUCH_CALIBRATE").is_some());
    assert!(help.get("CARTOGRAPHER_SCAN_MODEL").is_some());
    assert!(help.get("CARTOGRAPHER_TOUCH_MODEL").is_some());

    assert_eq!(
        client
            .script("CARTOGRAPHER_SCAN_CALIBRATE")
            .await
            .unwrap_err(),
        "Must home x and y before calibration"
    );
    assert_eq!(
        client
            .script("CARTOGRAPHER_TOUCH_CALIBRATE")
            .await
            .unwrap_err(),
        "Must home x and y before calibration"
    );
    assert_eq!(
        run(&bench, &mut client, "G28 Z").await.unwrap_err(),
        "Scan model not loaded."
    );
}

#[tokio::test]
async fn manual_scan_calibration_handles_abort_and_post_accept_sweep() {
    let (bench, mut client) = start_cartographer().await;

    run(&bench, &mut client, "G28 X Y").await.unwrap();
    client.output().await;

    client
        .script("CARTOGRAPHER_SCAN_CALIBRATE MODEL=Default METHOD=manual")
        .await
        .unwrap();

    assert_eq!(object(&bench, "manual_probe")["is_active"], json!(true));
    assert_eq!(object(&bench, "manual_probe")["z_position"], json!(240.0));
    assert_eq!(object(&bench, "toolhead")["homed_axes"], json!("xyz"));

    let lines = client.output().await;

    assert_eq!(
        lines[0],
        "Triggering manual probe, please bring nozzle to 0.1mm above the bed"
    );

    client.script("ABORT").await.unwrap();

    assert_eq!(object(&bench, "manual_probe")["is_active"], json!(false));
    assert_eq!(object(&bench, "toolhead")["homed_axes"], json!("xy"));
    assert_eq!(
        object(&bench, "cartographer")["scan"]["current_model"],
        json!("none")
    );
    assert_eq!(
        object(&bench, "configfile")["save_config_pending"],
        json!(false)
    );

    client
        .script("CARTOGRAPHER_SCAN_CALIBRATE MODEL=Default METHOD=manual")
        .await
        .unwrap();
    client.output().await;
    client.script("TESTZ Z=-0.5").await.unwrap();
    client.output().await;

    let accept = client.run("ACCEPT").await;

    bench.advance(2.0);

    assert!((object(&bench, "toolhead")["position"][2].as_f64().unwrap() - 5.5).abs() < 0.01);

    bench.advance(6.0);

    assert!((object(&bench, "toolhead")["position"][2].as_f64().unwrap() - 0.1).abs() < 0.01);

    bench.advance(5.0);
    client.reply(accept).await.unwrap();

    assert!((object(&bench, "toolhead")["position"][2].as_f64().unwrap() - 5.0).abs() < 0.01);
    assert_eq!(object(&bench, "toolhead")["homed_axes"], json!("xyz"));
    assert_eq!(
        object(&bench, "cartographer")["scan"],
        json!({"current_model": "default", "models": "default", "last_z_result": null})
    );
    assert_eq!(
        object(&bench, "configfile")["save_config_pending"],
        json!(true)
    );
    assert!(
        object(&bench, "configfile")["save_config_pending_items"]["cartographer scan_model default"]
            .is_object()
    );
    assert_eq!(
        client.output().await,
        [
            "Scan model 'default' has been saved for the current session.\n\
             The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer."
        ]
    );
}

#[tokio::test]
async fn touch_calibration_enforces_temperature_and_no_threshold_fault_answers_ok() {
    let (bench, mut client) = start_cartographer().await;

    run(&bench, &mut client, "G28 X Y").await.unwrap();
    complete_scan_by_hand(&bench, &mut client, "default").await;
    client.output().await;

    client.script("M104 S160").await.unwrap();

    let hot_target = run(&bench, &mut client, "CARTOGRAPHER_TOUCH_CALIBRATE")
        .await
        .unwrap_err();

    assert_eq!(
        hot_target,
        "Nozzle temperature must be below 150C, was 160.0C"
    );

    bench.advance(40.0);
    client.script("M104 S0").await.unwrap();

    let hot_actual = run(&bench, &mut client, "CARTOGRAPHER_TOUCH_CALIBRATE")
        .await
        .unwrap_err();

    assert!(hot_actual.starts_with("Nozzle temperature must be below 150C, was "));

    bench.advance(200.0);
    client.output().await;

    bench.simulator.fail_cartographer_touch().unwrap();
    run(
        &bench,
        &mut client,
        "CARTOGRAPHER_TOUCH_CALIBRATE START=500 MAX=5000",
    )
    .await
    .unwrap();

    let failed_lines = client.output().await;

    assert!(failed_lines.iter().any(|line| {
        line == "Failed to find reliable threshold in range 500-5000.\n\
                 Try increasing MAX:\n\
                 <a class=\"command\">CARTOGRAPHER_TOUCH_CALIBRATE START=5000 MAX=7500</a>"
    }));
    assert_eq!(
        object(&bench, "cartographer")["touch"]["current_model"],
        json!("none")
    );
    assert_eq!(object(&bench, "cartographer")["touch"]["models"], json!(""));
}

#[tokio::test]
async fn touch_calibration_saves_model_and_unlocks_scan_by_touch() {
    let (bench, mut client) = start_cartographer().await;

    run(&bench, &mut client, "G28 X Y").await.unwrap();

    assert_eq!(
        run(
            &bench,
            &mut client,
            "CARTOGRAPHER_SCAN_CALIBRATE METHOD=touch"
        )
        .await
        .unwrap_err(),
        "Z axis must be homed before probing"
    );

    complete_scan_by_hand(&bench, &mut client, "default").await;
    client.output().await;

    assert_eq!(
        run(
            &bench,
            &mut client,
            "CARTOGRAPHER_SCAN_CALIBRATE METHOD=touch"
        )
        .await
        .unwrap_err(),
        "Touch model not loaded."
    );

    run(
        &bench,
        &mut client,
        "CARTOGRAPHER_TOUCH_CALIBRATE START=5000 MAX=7500",
    )
    .await
    .unwrap();

    let passed_lines = client.output().await;

    assert!(
        passed_lines
            .iter()
            .any(|line| line.starts_with("Starting touch calibration (speed=2, range=5000-7500)"))
    );
    assert!(
        passed_lines
            .iter()
            .any(|line| line.contains("looks promising, verifying with 10 touch samples..."))
    );
    assert!(passed_lines.iter().any(|line| {
        line == "Touch model 'default' has been saved for the current session.\n\
                 The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer."
    }));
    assert_eq!(
        object(&bench, "cartographer")["touch"],
        json!({"current_model": "default", "models": "default", "last_z_result": null})
    );
    assert!(
        object(&bench, "configfile")["save_config_pending_items"]["cartographer touch_model default"]
            .is_object()
    );

    client.output().await;
    run(
        &bench,
        &mut client,
        "CARTOGRAPHER_SCAN_CALIBRATE MODEL=Touch_Refined METHOD=touch",
    )
    .await
    .unwrap();

    assert_eq!(
        object(&bench, "cartographer")["scan"],
        json!({
            "current_model": "touch_refined",
            "models": "default, touch_refined",
            "last_z_result": null
        })
    );
}

#[tokio::test]
async fn models_persist_across_save_config_and_non_default_is_not_auto_loaded_on_restart() {
    let (bench, mut client) = start_cartographer().await;

    run(&bench, &mut client, "G28 X Y").await.unwrap();
    complete_scan_by_hand(&bench, &mut client, "Warm").await;
    run(
        &bench,
        &mut client,
        "CARTOGRAPHER_TOUCH_CALIBRATE MODEL=Warm",
    )
    .await
    .unwrap();

    assert_eq!(
        object(&bench, "cartographer")["scan"]["current_model"],
        json!("warm")
    );
    assert_eq!(
        object(&bench, "cartographer")["touch"]["current_model"],
        json!("warm")
    );

    let mut client = save_config(&bench, &mut client).await;

    assert_eq!(
        object(&bench, "configfile")["save_config_pending"],
        json!(false)
    );
    assert_eq!(
        object(&bench, "cartographer")["scan"],
        json!({"current_model": "none", "models": "warm", "last_z_result": null})
    );
    assert_eq!(
        object(&bench, "cartographer")["touch"],
        json!({"current_model": "none", "models": "warm", "last_z_result": null})
    );

    assert_eq!(
        client
            .script("CARTOGRAPHER_SCAN_MODEL LOAD=missing")
            .await
            .unwrap_err(),
        "Scan model missing not found"
    );
    assert_eq!(
        client
            .script("CARTOGRAPHER_TOUCH_MODEL LOAD=missing")
            .await
            .unwrap_err(),
        "Touch model missing not found"
    );

    client.output().await;
    client
        .script("CARTOGRAPHER_SCAN_MODEL LOAD=Warm")
        .await
        .unwrap();
    client
        .script("CARTOGRAPHER_TOUCH_MODEL LOAD=Warm")
        .await
        .unwrap();

    assert_eq!(
        client.output().await,
        ["Loading scan model: warm", "Loading touch model: warm"]
    );
    assert_eq!(
        object(&bench, "cartographer")["scan"]["current_model"],
        json!("warm")
    );
    assert_eq!(
        object(&bench, "cartographer")["touch"]["current_model"],
        json!("warm")
    );

    run(&bench, &mut client, "G28 X Y").await.unwrap();
    run(
        &bench,
        &mut client,
        "CARTOGRAPHER_TOUCH_CALIBRATE MODEL=default",
    )
    .await
    .unwrap();
    client
        .script("CARTOGRAPHER_SCAN_MODEL REMOVE=Warm")
        .await
        .unwrap();

    assert_eq!(
        object(&bench, "configfile")["save_config_pending_items"]["cartographer scan_model warm"],
        Value::Null
    );

    let _client = save_config(&bench, &mut client).await;

    assert_eq!(
        object(&bench, "cartographer")["scan"],
        json!({"current_model": "none", "models": "", "last_z_result": null})
    );
    assert_eq!(
        object(&bench, "cartographer")["touch"],
        json!({"current_model": "default", "models": "default, warm", "last_z_result": null})
    );
}
