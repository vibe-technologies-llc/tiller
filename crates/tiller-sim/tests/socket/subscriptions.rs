use serde_json::{Value, json};

use crate::client::Bench;

#[tokio::test]
async fn a_subscription_starts_full_and_goes_on_with_what_changed() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let first = client
        .call(
            "objects/subscribe",
            json!({
                "objects": {"extruder": null, "fan": null},
                "response_template": {"method": "process_status_update"}
            }),
        )
        .await
        .unwrap();

    assert_eq!(first["status"]["extruder"]["target"], 0.0);
    assert_eq!(first["status"]["extruder"]["can_extrude"], false);
    assert_eq!(first["status"]["fan"], json!({"speed": 0.0, "rpm": null}));

    client.script("M104 S200\nM106 S127.5").await.unwrap();
    bench.advance(0.25);

    let updates = client.updates().await;

    assert_eq!(
        updates,
        [json!({
            "method": "process_status_update",
            "params": {
                "eventtime": 0.25,
                "status": {
                    "extruder": {"target": 200.0, "power": 1.0},
                    "fan": {"speed": 0.5}
                }
            }
        })]
    );
}

#[tokio::test]
async fn updates_come_four_times_a_second_and_only_when_something_changed() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call(
            "objects/subscribe",
            json!({"objects": {"extruder": ["temperature"], "print_stats": null}}),
        )
        .await
        .unwrap();
    bench.advance(10.0);

    assert_eq!(client.updates().await, Vec::<Value>::new());

    client.script("M104 S200").await.unwrap();
    bench.advance(2.0);

    let updates = client.updates().await;

    assert_eq!(updates.len(), 7);

    for update in updates {
        let status = update["params"]["status"].as_object().unwrap();
        let fields = status["extruder"].as_object().unwrap();

        assert_eq!(status.len(), 1);
        assert_eq!(fields.keys().collect::<Vec<_>>(), ["temperature"]);
    }
}

#[tokio::test]
async fn each_connection_has_its_own_subscription_and_the_last_one_counts() {
    let bench = Bench::ready();
    let mut fan = bench.connect().await;
    let mut bed = bench.connect().await;

    for objects in [json!({"heater_bed": null}), json!({"fan": ["speed"]})] {
        fan.call("objects/subscribe", json!({"objects": objects}))
            .await
            .unwrap();
    }

    bed.call(
        "objects/subscribe",
        json!({"objects": {"heater_bed": ["target"]}, "response_template": {"key": 7}}),
    )
    .await
    .unwrap();
    bed.script("M140 S60\nM106").await.unwrap();
    bench.advance(1.0);

    assert_eq!(
        fan.updates().await,
        [json!({"params": {"eventtime": 0.25, "status": {"fan": {"speed": 1.0}}}})]
    );
    assert_eq!(
        bed.updates().await,
        [json!({
            "key": 7,
            "params": {"eventtime": 0.25, "status": {"heater_bed": {"target": 60.0}}}
        })]
    );
}

#[tokio::test]
async fn a_client_that_was_not_reading_gets_everything_in_order() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call("objects/subscribe", json!({"objects": {"toolhead": null}}))
        .await
        .unwrap();
    bench.advance(3600.0);

    let times: Vec<f64> = client
        .updates()
        .await
        .iter()
        .map(|update| update["params"]["eventtime"].as_f64().unwrap())
        .collect();

    assert_eq!(times.len(), 14_400);
    assert!(times.is_sorted());
}

#[tokio::test]
async fn gcode_output_reaches_those_who_asked_for_it() {
    let bench = Bench::ready();
    let mut listener = bench.connect().await;
    let mut other = bench.connect().await;

    listener
        .call(
            "gcode/subscribe_output",
            json!({"response_template": {"method": "process_gcode_response"}}),
        )
        .await
        .unwrap();
    other.script("FROBNICATE").await.unwrap();
    other.script("G1 E5").await.unwrap_err();

    assert_eq!(
        listener.updates().await,
        [
            "// Unknown command:\"FROBNICATE\"",
            "// Extrude below minimum temp\n// See the 'min_extrude_temp' config option for details",
            "!! Extrude below minimum temp",
        ]
        .map(|line| json!({"method": "process_gcode_response", "params": {"response": line}}))
    );
    assert_eq!(other.updates().await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_remote_method_is_called_on_the_connection_that_registered_it() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let params = json!({"frequency": 300});

    client
        .call(
            "register_remote_method",
            json!({"response_template": {"action": "beep"}, "remote_method": "paneldue_beep"}),
        )
        .await
        .unwrap();
    bench
        .simulator
        .call_remote_method("paneldue_beep", params.as_object().unwrap())
        .unwrap();

    let unknown = bench
        .simulator
        .call_remote_method("reboot", params.as_object().unwrap());

    assert_eq!(
        client.updates().await,
        [json!({"action": "beep", "params": {"frequency": 300}})]
    );
    assert_eq!(
        unknown.unwrap_err().to_string(),
        "no client registered the remote method reboot"
    );
}

#[tokio::test]
async fn a_macro_calls_a_remote_method_before_the_commands_after_it_run() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call(
            "register_remote_method",
            json!({"response_template": {"action": "beep"}, "remote_method": "beep"}),
        )
        .await
        .unwrap();

    let running = client
        .run("CALL_REMOTE_METHOD METHOD=beep FREQUENCY=300\nCALL_REMOTE_METHOD METHOD=nobodys\nG28")
        .await;

    assert_eq!(
        client.updates().await,
        [json!({"action": "beep", "params": {"frequency": "300"}})]
    );
    assert!(!client.has_reply(running).await);
}
