use std::{io::ErrorKind, time::Duration};

use serde_json::json;
use tiller_protocol::objects::{EXTRUDER, JobState, PRINT_STATS, PrintStats};
use tiller_sim::{Arrival, SimError, Simulator};

use crate::client::{Bench, Client};

const LONG_PRINT: &str = "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n";

#[tokio::test]
async fn an_emergency_stop_goes_past_a_running_script() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();
    client
        .call(
            "objects/subscribe",
            json!({"objects": {"webhooks": ["state"]}}),
        )
        .await
        .unwrap();

    let heating = client.run("M109 S215\nM117 warm").await;

    bench.advance(10.0);

    assert_eq!(
        client.call("emergency_stop", json!({})).await,
        Ok(json!({}))
    );

    let interrupted = client.reply(heating).await.unwrap_err();

    assert!(interrupted.starts_with("Shutdown due to webhooks request\nOnce the underlying"));
    assert!(interrupted.ends_with("Printer is shutdown\n"));
    assert!(
        client
            .output()
            .await
            .contains(&"// Klipper state: Shutdown".to_owned())
    );

    bench.advance(0.25);

    let update = client.updates().await.pop().unwrap();
    let status = bench.simulator.status();

    assert_eq!(
        update["params"]["status"],
        json!({"webhooks": {"state": "shutdown"}})
    );
    assert_eq!(status.raw(EXTRUDER).unwrap()["power"], 0.0);
    assert_eq!(client.script("G28").await, Err(interrupted));
}

#[tokio::test]
async fn m112_in_a_script_shuts_down_too() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.script("M112").await.unwrap();

    let info = client.call("info", json!({})).await.unwrap();

    assert_eq!(info["state"], "shutdown");
    assert!(
        info["state_message"]
            .as_str()
            .unwrap()
            .starts_with("Shutdown due to M112 command")
    );
}

#[tokio::test]
async fn homing_is_interrupted_by_a_shutdown() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28").await;

    bench.advance(0.5);
    bench
        .simulator
        .shut_down("MCU 'mcu' shutdown: Timer too close")
        .unwrap();

    assert_eq!(
        client.reply(homing).await,
        Err("Homing failed due to printer shutdown".to_owned())
    );
}

#[tokio::test]
async fn a_firmware_restart_hangs_up_and_comes_back_ready() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();

    let restart = client.send("gcode/firmware_restart", json!({})).await;

    bench.advance(0.75);

    assert!(client.is_hung_up().await);
    assert_eq!(client.kept_reply(restart).unwrap()["result"], json!({}));
    assert_eq!(
        Client::connect(&bench.simulator)
            .await
            .err()
            .unwrap()
            .kind(),
        ErrorKind::ConnectionRefused
    );

    bench.advance(1.0);

    let mut again = bench.connect().await;

    assert_eq!(
        again.call("info", json!({})).await.unwrap()["state"],
        "startup"
    );

    bench.advance(2.0);

    assert_eq!(
        again.call("info", json!({})).await.unwrap()["state"],
        "ready"
    );
    assert_eq!(
        bench.simulator.status().raw("toolhead").unwrap()["homed_axes"],
        ""
    );
}

#[tokio::test]
async fn after_a_shutdown_only_a_firmware_restart_helps() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.call("emergency_stop", json!({})).await.unwrap();
    client.call("gcode/restart", json!({})).await.unwrap();
    bench.advance(5.0);

    let mut again = bench.connect().await;

    let failed = again.call("info", json!({})).await.unwrap();

    assert_eq!(failed["state"], "error");
    assert!(
        failed["state_message"]
            .as_str()
            .unwrap()
            .starts_with("Can not update MCU 'mcu' config as it is shutdown")
    );

    again.script("FIRMWARE_RESTART").await.unwrap();
    bench.advance(5.0);

    let mut last = bench.connect().await;

    assert_eq!(
        last.call("info", json!({})).await.unwrap()["state"],
        "ready"
    );
}

#[tokio::test]
async fn a_shutdown_stops_the_print_from_reading_on() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    bench.write_gcode("long.gcode", LONG_PRINT);
    client
        .script("SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
    bench.advance(20.0);
    client.call("emergency_stop", json!({})).await.unwrap();

    let stopped = bench.simulator.status();

    bench.advance(60.0);

    let later = bench.simulator.status();

    assert_eq!(stopped.raw("virtual_sdcard").unwrap()["is_active"], false);
    assert_eq!(later.raw("virtual_sdcard"), stopped.raw("virtual_sdcard"));
    assert_eq!(
        later.raw("motion_report").unwrap()["live_position"],
        stopped.raw("motion_report").unwrap()["live_position"]
    );
}

#[tokio::test]
async fn a_filament_sensor_switched_off_pauses_nothing_and_says_so() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    bench.write_gcode("long.gcode", LONG_PRINT);
    client
        .script("SET_FILAMENT_SENSOR SENSOR=runout ENABLE=0")
        .await
        .unwrap();
    client
        .script("SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
    bench.advance(10.0);
    bench.simulator.run_out_of_filament().unwrap();
    bench.advance(10.0);

    let status = bench.simulator.status();
    let job: PrintStats = status.read(PRINT_STATS).unwrap();

    assert_eq!(job.state, JobState::Printing);
    assert_eq!(
        status.raw("filament_switch_sensor runout").unwrap(),
        &json!({"filament_detected": false, "enabled": false})
    );

    let switched_on = client
        .run("SET_FILAMENT_SENSOR SENSOR=runout ENABLE=1")
        .await;
    let unknown = client.run("SET_FILAMENT_SENSOR SENSOR=gone ENABLE=0").await;

    client.updates().await;
    bench.advance(600.0);

    client.reply(switched_on).await.unwrap();

    assert!(client.reply(unknown).await.is_err());
    assert_eq!(
        bench
            .simulator
            .status()
            .raw("filament_switch_sensor runout")
            .unwrap()["enabled"],
        true
    );
}

#[tokio::test]
async fn running_out_of_filament_pauses_the_print() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    bench.write_gcode("long.gcode", LONG_PRINT);
    client
        .script("SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
    bench.advance(10.0);
    bench.simulator.run_out_of_filament().unwrap();
    bench.advance(60.0);

    let status = bench.simulator.status();
    let job: PrintStats = status.read(PRINT_STATS).unwrap();

    assert_eq!(job.state, JobState::Paused);
    assert_eq!(status.raw("pause_resume").unwrap()["is_paused"], true);
    assert_eq!(
        status.raw("filament_switch_sensor runout").unwrap(),
        &json!({"filament_detected": false, "enabled": true})
    );

    bench.simulator.insert_filament().unwrap();
    client.script("RESUME").await.unwrap();

    let job: PrintStats = bench.simulator.status().read(PRINT_STATS).unwrap();

    assert_eq!(job.state, JobState::Printing);
}

#[tokio::test]
async fn dropped_connections_may_be_made_again_at_once() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.script("M104 S200").await.unwrap();
    bench.simulator.drop_connections();

    assert!(client.is_hung_up().await);

    let mut again = bench.connect().await;

    bench.advance(1.0);

    assert_eq!(again.updates().await, Vec::<serde_json::Value>::new());
    assert_eq!(
        bench.simulator.status().raw(EXTRUDER).unwrap()["target"],
        200.0
    );
}

#[tokio::test]
async fn a_vanished_printer_stays_away_until_it_is_brought_back() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.script("M104 S200").await.unwrap();
    bench.advance(30.0);
    bench.simulator.vanish().unwrap();
    bench.advance(30.0);

    assert!(client.is_hung_up().await);
    assert!(Client::connect(&bench.simulator).await.is_err());
    assert!(bench.simulator.status().is_empty());

    bench
        .simulator
        .come_back(Arrival::Failed("Unable to parse option".to_owned()))
        .unwrap();

    let mut again = bench.connect().await;

    let info = again.call("info", json!({})).await.unwrap();

    assert_eq!(info["state"], "error");
    assert!(
        info["state_message"]
            .as_str()
            .unwrap()
            .ends_with("Printer is halted\n")
    );

    bench.simulator.come_back(Arrival::Ready).unwrap();

    let extruder = bench.simulator.status();
    let extruder = extruder.raw(EXTRUDER).unwrap();

    assert_eq!(extruder["target"], 0.0);
    assert!((60.0..150.0).contains(&extruder["temperature"].as_f64().unwrap()));
}

#[tokio::test]
async fn a_test_can_wait_for_what_it_was_sent() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let waiting = bench
        .simulator
        .until(|simulator| simulator.scripts().len() == 2);
    let sending = async {
        client.script("M117 one").await.unwrap();
        client.script("M117 two").await.unwrap();
    };

    tokio::join!(waiting, sending);

    assert_eq!(bench.simulator.scripts(), ["M117 one", "M117 two"]);
}

#[tokio::test]
async fn a_socket_in_use_is_left_alone_and_a_stale_one_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("klippy.sock");

    let start = || Simulator::start(&path, folder.path(), Arrival::Ready);

    let first = start().unwrap();

    assert!(matches!(start(), Err(SimError::SocketInUse { .. })));

    drop(first);

    let second = start().unwrap();

    second.advance(Duration::from_secs(1)).unwrap();

    assert!(Client::connect(&second).await.is_ok());
}
