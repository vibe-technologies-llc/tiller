use serde_json::{Value, json};
use tiller_sim::Arrival;

use crate::client::Bench;

#[tokio::test]
async fn info_says_who_answers_and_in_what_state() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let info = client
        .call(
            "info",
            json!({"client_info": {"program": "test", "version": "1"}}),
        )
        .await
        .unwrap();

    assert_eq!(info["state"], "ready");
    assert_eq!(info["state_message"], "Printer is ready");
    assert_eq!(info["process_id"], std::process::id());

    for field in [
        "hostname",
        "klipper_path",
        "python_path",
        "log_file",
        "config_file",
        "software_version",
        "cpu_info",
    ] {
        assert!(info[field].is_string(), "{field}");
    }
}

#[tokio::test]
async fn requests_are_refused_in_klippers_words() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let cases = [
        (
            "machine/reboot",
            json!({}),
            "webhooks: No registered callback for path 'machine/reboot'",
        ),
        ("gcode/script", json!({}), "Missing Argument [script]"),
        (
            "gcode/script",
            json!({"script": 5}),
            "Invalid Argument Type [script]",
        ),
        ("objects/query", json!({}), "Missing Argument [objects]"),
        (
            "objects/subscribe",
            json!({"objects": {"fan": "speed"}}),
            "Invalid argument",
        ),
        (
            "gcode/subscribe_output",
            json!({"response_template": []}),
            "Invalid Argument Type [response_template]",
        ),
        (
            "register_remote_method",
            json!({"response_template": {}}),
            "Missing Argument [remote_method]",
        ),
    ];

    for (method, params, words) in cases {
        assert_eq!(client.call(method, params).await, Err(words.to_owned()));
    }
}

#[tokio::test]
async fn what_is_no_request_is_skipped_and_the_connection_goes_on() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.send_raw("not json").await;
    client
        .send_raw(r#"{"method": "gcode/script", "params": {"script": "M117 no id"}}"#)
        .await;

    let help = client.call("gcode/help", json!({})).await.unwrap();
    let status = bench.simulator.status();

    assert_eq!(help["PAUSE"], "Pauses the current print");
    assert_eq!(status.raw("display_status").unwrap()["message"], "no id");
    assert_eq!(client.updates().await, Vec::<Value>::new());
}

#[tokio::test]
async fn every_listed_object_can_be_queried() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let listed = client.call("objects/list", json!({})).await.unwrap();
    let names = listed["objects"].as_array().unwrap();
    let objects: Value = names
        .iter()
        .map(|name| (name.as_str().unwrap().to_owned(), Value::Null))
        .collect();
    let answer = client
        .call("objects/query", json!({"objects": objects}))
        .await
        .unwrap();

    for name in [
        "webhooks",
        "configfile",
        "toolhead",
        "gcode_move",
        "motion_report",
        "extruder",
        "heater_bed",
        "heaters",
        "temperature_sensor chamber",
        "fan",
        "heater_fan hotend_fan",
        "output_pin caselight",
        "output_pin supply",
        "neopixel toolhead",
        "print_stats",
        "virtual_sdcard",
        "display_status",
        "pause_resume",
        "idle_timeout",
        "exclude_object",
        "bed_mesh",
        "system_stats",
        "mcu",
        "filament_switch_sensor runout",
        "stepper_enable",
        "gcode_macro START_PRINT",
    ] {
        let fields = answer["status"][name].as_object().unwrap();

        assert!(names.contains(&json!(name)), "{name}");
        assert!(!fields.is_empty(), "{name}");
    }

    assert_eq!(
        answer["status"]["configfile"]["save_config_pending"],
        json!(false)
    );
}

#[tokio::test]
async fn a_query_picks_fields_and_unknown_ones_are_null() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let answer = client
        .call(
            "objects/query",
            json!({"objects": {"webhooks": ["state", "mood"], "servo flap": null}}),
        )
        .await
        .unwrap();

    assert_eq!(
        answer,
        json!({
            "eventtime": 0.0,
            "status": {"webhooks": {"state": "ready", "mood": null}, "servo flap": {}}
        })
    );
}

#[tokio::test]
async fn before_the_configuration_is_loaded_little_is_there() {
    let bench = Bench::new(Arrival::Starting);
    let mut client = bench.connect().await;

    let info = client.call("info", json!({})).await.unwrap();
    let early = client.call("objects/list", json!({})).await.unwrap();
    let refused = client.script("G28").await.unwrap_err();
    let pause = client.call("pause_resume/pause", json!({})).await;

    assert_eq!(info["state"], "startup");
    assert_eq!(
        early,
        json!({"objects": ["gcode", "webhooks", "configfile"]})
    );
    assert!(refused.contains("Printer is not ready"));
    assert!(pause.unwrap_err().contains("No registered callback"));

    bench.simulator.finish_startup().unwrap();

    let endpoints = client.call("list_endpoints", json!({})).await.unwrap();

    assert_eq!(
        client.call("info", json!({})).await.unwrap()["state"],
        "ready"
    );
    assert!(
        endpoints["endpoints"]
            .as_array()
            .unwrap()
            .contains(&json!("pause_resume/pause"))
    );
}

#[tokio::test]
async fn endstops_are_reported_open_until_the_axis_sits_on_them() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let before = client.call("query_endstops/status", json!({})).await;

    assert_eq!(before, Ok(json!({"x": "open", "y": "open", "z": "open"})));

    let homing = client.run("G28 X").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();

    let after = client.call("query_endstops/status", json!({})).await;

    assert_eq!(
        after,
        Ok(json!({"x": "TRIGGERED", "y": "open", "z": "open"}))
    );
}
