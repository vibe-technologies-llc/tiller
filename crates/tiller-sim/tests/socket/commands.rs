use serde_json::json;
use tiller_protocol::objects::{
    EXTRUDER, GCODE_MOVE, GcodeMove, HEATER_BED, Heater, TOOLHEAD, Toolhead,
};

use crate::client::Bench;

#[tokio::test]
async fn a_heat_up_answers_when_it_is_warm_and_nothing_waits_behind_it() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let heating = client.run("M140 S60\nM109 S215").await;

    bench.advance(20.0);

    let halfway: Heater = bench.simulator.status().read(EXTRUDER).unwrap();

    assert!(halfway.is_heating());
    assert!((100.0..200.0).contains(&halfway.temperature));
    assert!(!client.has_reply(heating).await);

    bench.advance(100.0);

    assert_eq!(client.reply(heating).await, Ok(json!({})));

    let status = bench.simulator.status();
    let extruder: Heater = status.read(EXTRUDER).unwrap();
    let bed: Heater = status.read(HEATER_BED).unwrap();

    assert!((extruder.temperature - 215.0).abs() < 1.0);
    assert!((bed.temperature - 60.0).abs() < 1.0);
    assert_eq!(bed.target, 60.0);
}

#[tokio::test]
async fn homing_takes_time_and_then_the_head_may_move() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    assert_eq!(
        client.script("G1 X200").await,
        Err("Must home axis first: 200.000 0.000 0.000 [0.000]".to_owned())
    );

    let homing = client.run("G28").await;

    bench.advance(0.5);

    assert!(!client.has_reply(homing).await);

    bench.advance(10.0);
    client.reply(homing).await.unwrap();

    let homed: Toolhead = bench.simulator.status().read(TOOLHEAD).unwrap();

    assert!(homed.is_homed());

    client.run("G1 X100 Y50 F6000").await;
    bench.advance(0.5);

    let status = bench.simulator.status();
    let moving: Toolhead = status.read(TOOLHEAD).unwrap();
    let live = &status.raw("motion_report").unwrap()["live_position"];

    assert_eq!(moving.position, [100.0, 50.0, 0.0, 0.0]);
    assert!((live[0].as_f64().unwrap() - 44.72).abs() < 0.01);
    assert_eq!(
        client.script("G1 X400").await,
        Err("Move out of range: 400.000 50.000 0.000 [0.000]".to_owned())
    );
}

#[tokio::test]
async fn a_script_waits_while_the_moves_before_it_fill_the_queue() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();

    let long = client.run("G1 X200 F600").await;
    let next = client.run("M117 after").await;

    bench.advance(18.75);

    assert!(!client.has_reply(long).await);
    assert!(!client.has_reply(next).await);

    bench.advance(0.25);

    assert!(client.has_reply(long).await);
    assert!(client.has_reply(next).await);
}

#[tokio::test]
async fn overrides_and_offsets_show_in_gcode_move() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();
    client
        .script("G91\nG1 Z5 F600\nM220 S150\nM221 S95\nSET_GCODE_OFFSET Z_ADJUST=0.05 MOVE=1")
        .await
        .unwrap();

    let moves: GcodeMove = bench.simulator.status().read(GCODE_MOVE).unwrap();

    assert!(!moves.absolute_coordinates);
    assert_eq!(moves.speed_factor, 1.5);
    assert_eq!(moves.extrude_factor, 0.95);
    assert_eq!(moves.homing_origin, [0.0, 0.0, 0.05, 0.0]);
    assert!((moves.gcode_position[2] - 5.0).abs() < 1e-9);
}

#[tokio::test]
async fn outputs_are_set_and_wrong_names_are_told_apart() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client
        .script(
            "SET_PIN PIN=caselight VALUE=0.4\n\
             SET_PIN PIN=supply VALUE=1\n\
             SET_FAN_SPEED FAN=exhaust SPEED=0.6\n\
             SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=50\n\
             SET_GCODE_VARIABLE MACRO=START_PRINT VARIABLE=bed_temp VALUE=\"[70, 'PETG']\"",
        )
        .await
        .unwrap();
    bench.advance(1.0);

    let status = bench.simulator.status();

    assert_eq!(status.raw("output_pin caselight").unwrap()["value"], 0.4);
    assert_eq!(status.raw("output_pin supply").unwrap()["value"], 1.0);
    assert_eq!(status.raw("fan_generic exhaust").unwrap()["speed"], 0.6);
    assert_eq!(status.raw(HEATER_BED).unwrap()["target"], 50.0);
    assert_eq!(
        status.raw("gcode_macro START_PRINT").unwrap()["bed_temp"],
        json!([70, "PETG"])
    );

    for (script, words) in [
        (
            "SET_PIN PIN=laser VALUE=1",
            "The value 'laser' is not valid for PIN. Options: 'caselight', 'supply'",
        ),
        ("SET_PIN PIN=supply VALUE=0.5", "Invalid pin value"),
        (
            "SET_PIN PIN=caselight VALUE=2",
            "Error on 'SET_PIN PIN=caselight VALUE=2': VALUE must have maximum of 1.0",
        ),
        (
            "M104 S500",
            "Requested temperature (500.0) out of range (0.0:300.0)",
        ),
        (
            "SET_GCODE_VARIABLE MACRO=START_PRINT VARIABLE=mood VALUE=1",
            "Unknown gcode_macro variable 'mood'",
        ),
        (
            "BED_MESH_PROFILE LOAD=pei",
            "bed_mesh: Unknown profile [pei]",
        ),
    ] {
        assert_eq!(client.script(script).await, Err(words.to_owned()));
    }
}

#[tokio::test]
async fn turning_heaters_off_clears_every_target() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    client.script("M104 S200\nM140 S60").await.unwrap();
    bench.advance(30.0);
    client.script("TURN_OFF_HEATERS").await.unwrap();

    let warm: Heater = bench.simulator.status().read(EXTRUDER).unwrap();

    bench.advance(60.0);

    let status = bench.simulator.status();
    let cooler: Heater = status.read(EXTRUDER).unwrap();

    assert_eq!(warm.target, 0.0);
    assert!(cooler.temperature < warm.temperature);
    assert_eq!(cooler.power, 0.0);
    assert_eq!(status.raw(HEATER_BED).unwrap()["target"], 0.0);
    assert_eq!(status.raw("heater_fan hotend_fan").unwrap()["speed"], 1.0);
}

#[tokio::test]
async fn a_calibrated_mesh_is_kept_under_its_name() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let unhomed = client.script("BED_MESH_CALIBRATE").await.unwrap_err();

    assert!(unhomed.starts_with("Must home axis first"));

    let calibration = client.run("G28\nBED_MESH_CALIBRATE PROFILE=pei").await;

    bench.advance(20.0);

    let probing = bench.simulator.status();

    assert_eq!(probing.raw("bed_mesh").unwrap()["profile_name"], "");
    assert_eq!(probing.raw("bed_mesh").unwrap()["mesh_matrix"], json!([[]]));

    bench.advance(300.0);
    client.reply(calibration).await.unwrap();

    let status = bench.simulator.status();
    let mesh = status.raw("bed_mesh").unwrap();
    let config = status.raw("configfile").unwrap();

    assert_eq!(mesh["profile_name"], "pei");
    assert_eq!(mesh["probed_matrix"].as_array().unwrap().len(), 5);
    assert_eq!(mesh["mesh_matrix"].as_array().unwrap().len(), 13);
    assert!(mesh["profiles"]["pei"]["mesh_params"].is_object());
    assert_eq!(config["save_config_pending"], true);
    assert!(config["save_config_pending_items"]["bed_mesh pei"].is_object());
}

#[tokio::test]
async fn a_macro_runs_its_lines_as_one_script() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let start = client
        .run("START_PRINT BED_TEMP=50 EXTRUDER_TEMP=180\nM117 go")
        .await;

    bench.advance(20.0);

    assert!(!client.has_reply(start).await);

    bench.advance(120.0);
    client.reply(start).await.unwrap();

    let status = bench.simulator.status();

    assert_eq!(status.raw(HEATER_BED).unwrap()["target"], 50.0);
    assert_eq!(status.raw(EXTRUDER).unwrap()["target"], 180.0);
    assert!(status.read::<Toolhead>(TOOLHEAD).unwrap().is_homed());
    assert_eq!(status.raw("display_status").unwrap()["message"], "go");
}

#[tokio::test]
async fn an_idle_printer_turns_itself_off_after_ten_minutes() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28\nM104 S200").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();

    assert_eq!(
        bench.simulator.status().raw("idle_timeout").unwrap()["state"],
        "Ready"
    );

    bench.advance(601.0);

    let status = bench.simulator.status();

    assert_eq!(status.raw("idle_timeout").unwrap()["state"], "Idle");
    assert_eq!(status.raw(EXTRUDER).unwrap()["target"], 0.0);
    assert_eq!(status.raw(TOOLHEAD).unwrap()["homed_axes"], "");
}
