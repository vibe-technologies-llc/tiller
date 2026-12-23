use serde_json::{Value, json};
use tiller_protocol::objects::{EXTRUDER, TOOLHEAD};

use crate::client::{Bench, Client};

const LIGHT: &str = "neopixel toolhead";

async fn listen(bench: &Bench) -> Client {
    let mut client = bench.connect().await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();

    client
}

async fn refused(client: &mut Client, cases: &[(&str, &str)]) {
    for (script, words) in cases {
        assert_eq!(client.script(script).await, Err((*words).to_owned()));
    }

    client.output().await;
}

fn field(bench: &Bench, object: &str, name: &str) -> Value {
    bench.simulator.status().raw(object).unwrap()[name].clone()
}

#[tokio::test]
async fn velocity_limits_are_told_and_changed() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client.script("SET_VELOCITY_LIMIT").await.unwrap();

    assert_eq!(
        client.output().await,
        ["// max_velocity: 300.000000\n// max_accel: 5000.000000\n\
             // minimum_cruise_ratio: 0.500000\n// square_corner_velocity: 5.000000"]
    );

    client
        .script(
            "SET_VELOCITY_LIMIT VELOCITY=100 ACCEL=2000 \
             MINIMUM_CRUISE_RATIO=0.25 SQUARE_CORNER_VELOCITY=0",
        )
        .await
        .unwrap();

    assert_eq!(client.output().await, Vec::<String>::new());
    assert_eq!(field(&bench, TOOLHEAD, "max_velocity"), 100.0);
    assert_eq!(field(&bench, TOOLHEAD, "max_accel"), 2000.0);
    assert_eq!(field(&bench, TOOLHEAD, "minimum_cruise_ratio"), 0.25);
    assert_eq!(field(&bench, TOOLHEAD, "square_corner_velocity"), 0.0);

    refused(
        &mut client,
        &[
            (
                "SET_VELOCITY_LIMIT VELOCITY=0",
                "Error on 'SET_VELOCITY_LIMIT VELOCITY=0': VELOCITY must be above 0.0",
            ),
            (
                "SET_VELOCITY_LIMIT ACCEL=fast",
                "Error on 'SET_VELOCITY_LIMIT ACCEL=fast': unable to parse fast",
            ),
            (
                "SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY=-1",
                "Error on 'SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY=-1': \
                 SQUARE_CORNER_VELOCITY must have minimum of 0.0",
            ),
            (
                "SET_VELOCITY_LIMIT ACCEL=1 MINIMUM_CRUISE_RATIO=1",
                "Error on 'SET_VELOCITY_LIMIT ACCEL=1 MINIMUM_CRUISE_RATIO=1': \
                 MINIMUM_CRUISE_RATIO must be below 1.0",
            ),
        ],
    )
    .await;

    assert_eq!(field(&bench, TOOLHEAD, "max_accel"), 2000.0);
}

#[tokio::test]
async fn a_lower_velocity_limit_makes_moves_take_longer_until_a_restart() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let homing = client.run("G28\nSET_VELOCITY_LIMIT VELOCITY=20").await;

    bench.advance(10.0);
    client.reply(homing).await.unwrap();
    client.run("G1 X200 F6000").await;
    bench.advance(5.0);

    let live = field(&bench, "motion_report", "live_velocity");

    assert_eq!(live, 20.0);

    client.run("RESTART").await;
    bench.advance(20.0);

    assert_eq!(field(&bench, TOOLHEAD, "max_velocity"), 300.0);
}

#[tokio::test]
async fn m204_sets_the_acceleration() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client.script("M204 S1500").await.unwrap();

    assert_eq!(field(&bench, TOOLHEAD, "max_accel"), 1500.0);

    client.script("M204 P900 T700").await.unwrap();

    assert_eq!(field(&bench, TOOLHEAD, "max_accel"), 700.0);

    client.script("M204 P900").await.unwrap();

    assert_eq!(field(&bench, TOOLHEAD, "max_accel"), 700.0);
    assert_eq!(
        client.output().await,
        ["// Invalid M204 command \"M204 P900\""]
    );
}

#[tokio::test]
async fn pressure_advance_is_set_and_always_told() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client.script("SET_PRESSURE_ADVANCE").await.unwrap();
    client
        .script("SET_PRESSURE_ADVANCE EXTRUDER=extruder ADVANCE=0.055 SMOOTH_TIME=0.02")
        .await
        .unwrap();

    assert_eq!(
        client.output().await,
        [
            "// pressure_advance: 0.040000\n// pressure_advance_smooth_time: 0.040000",
            "// pressure_advance: 0.055000\n// pressure_advance_smooth_time: 0.020000"
        ]
    );
    assert_eq!(field(&bench, EXTRUDER, "pressure_advance"), 0.055);
    assert_eq!(field(&bench, EXTRUDER, "smooth_time"), 0.02);

    refused(
        &mut client,
        &[
            (
                "SET_PRESSURE_ADVANCE ADVANCE=-1",
                "Error on 'SET_PRESSURE_ADVANCE ADVANCE=-1': ADVANCE must have minimum of 0.0",
            ),
            (
                "SET_PRESSURE_ADVANCE SMOOTH_TIME=0.5",
                "Error on 'SET_PRESSURE_ADVANCE SMOOTH_TIME=0.5': \
                 SMOOTH_TIME must have maximum of 0.2",
            ),
            (
                "SET_PRESSURE_ADVANCE EXTRUDER=other ADVANCE=1",
                "The value 'other' is not valid for EXTRUDER. Options: 'extruder'",
            ),
        ],
    )
    .await;

    assert_eq!(field(&bench, EXTRUDER, "pressure_advance"), 0.055);
}

#[tokio::test]
async fn messages_are_echoed_behind_their_prefix() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client
        .script(
            "M118 Layer 3 of 9\n\
             M118 100% done\n\
             RESPOND MSG=\"over; and # out\"\n\
             RESPOND TYPE=ECHO MSG=hello\n\
             RESPOND TYPE=echo_no_space MSG=tight\n\
             RESPOND TYPE=command MSG=action:pause\n\
             RESPOND TYPE=error MSG=oh\n\
             RESPOND TYPE=error PREFIX='>>' MSG=mine\n\
             RESPOND",
        )
        .await
        .unwrap();

    assert_eq!(
        client.output().await,
        [
            "echo: Layer 3 of 9",
            "echo: 100% done",
            "echo: over; and # out",
            "echo: hello",
            "echo:tight",
            "// action:pause",
            "!! oh",
            ">> mine",
            "echo: "
        ]
    );

    refused(
        &mut client,
        &[(
            "RESPOND TYPE=Shout MSG=hi",
            "RESPOND TYPE 'shout' is invalid. Must be one of 'echo', 'command', or 'error'",
        )],
    )
    .await;
}

#[tokio::test]
async fn the_position_and_the_version_are_told_when_asked() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    let homing = client.run("G28\nG1 X10 Y20.5 Z5 F6000\nG92 X0").await;

    bench.advance(30.0);
    client.reply(homing).await.unwrap();
    client.output().await;
    client.script("M114\nM115").await.unwrap();

    let output = client.output().await;

    assert_eq!(output[0], "X:0.000 Y:20.500 Z:5.000 E:0.000");
    assert!(output[1].starts_with("// FIRMWARE_NAME:Klipper FIRMWARE_VERSION:v"));
}

#[tokio::test]
async fn a_shut_down_printer_still_answers_what_klipper_does() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client.call("emergency_stop", json!({})).await.unwrap();
    client.output().await;
    client
        .script("M114\nM115\nM118 still here\nRESPOND MSG=too")
        .await
        .unwrap();

    let output = client.output().await;
    let listed = field(&bench, "gcode", "commands");

    assert_eq!(output.len(), 4);
    assert_eq!(output[2..], ["echo: still here", "echo: too"]);

    for name in ["M114", "M115", "M118", "RESPOND"] {
        assert!(listed[name].is_object(), "{name}");
    }

    for name in ["SAVE_CONFIG", "SET_LED", "SET_VELOCITY_LIMIT"] {
        let refusal = client.script(name).await.unwrap_err();

        assert!(
            refusal.starts_with("Shutdown due to webhooks request"),
            "{name}"
        );
        assert!(listed[name].is_null(), "{name}");
    }
}

#[tokio::test]
async fn before_the_configuration_is_loaded_only_the_version_is_told() {
    let bench = Bench::new(tiller_sim::Arrival::Starting);
    let mut client = listen(&bench).await;

    client.script("M115").await.unwrap();

    assert_eq!(client.output().await.len(), 1);

    for script in ["M114", "M118 hello", "RESPOND MSG=hello"] {
        let refusal = client.script(script).await.unwrap_err();

        assert!(refusal.contains("Printer is not ready"), "{script}");
    }
}

#[tokio::test]
async fn help_lists_what_can_be_asked_for_now() {
    let bench = Bench::ready();
    let mut client = listen(&bench).await;

    client.script("HELP").await.unwrap();

    let ready = client.output().await;

    client.call("emergency_stop", json!({})).await.unwrap();
    client.output().await;
    client.script("HELP").await.unwrap();

    let shut_down = client.output().await;

    assert_eq!(ready.len(), 1);
    assert!(
        ready[0].starts_with("// Available extended commands:\n// BED_MESH_CALIBRATE: Perform")
    );
    assert!(ready[0].contains("\n// PAUSE     : Pauses the current print\n"));
    assert_eq!(
        shut_down,
        ["// Printer is not ready - not all commands available.\n\
          // Available extended commands:\n\
          // FIRMWARE_RESTART: Restart firmware, host, and reload config\n\
          // HELP      : Report the list of available extended G-Code commands\n\
          // RESPOND   : Echo the message prepended with a prefix\n\
          // RESTART   : Reload config file and restart host software"]
    );
}

#[tokio::test]
async fn a_light_is_coloured_whole_or_one_chip_at_a_time() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;
    let dark = json!([0.0, 0.0, 0.0, 0.0]);

    assert_eq!(
        field(&bench, LIGHT, "color_data"),
        json!([dark, dark, dark])
    );

    client
        .script("SET_LED LED=toolhead RED=1 GREEN=0.5 WHITE=0.25")
        .await
        .unwrap();
    client
        .script("SET_LED LED=toolhead BLUE=1 INDEX=2 TRANSMIT=0 SYNC=0")
        .await
        .unwrap();

    let warm = json!([1.0, 0.5, 0.0, 0.25]);
    let blue = json!([0.0, 0.0, 1.0, 0.0]);

    assert_eq!(
        field(&bench, LIGHT, "color_data"),
        json!([warm, blue, warm])
    );

    refused(
        &mut client,
        &[
            ("SET_LED RED=1", "Error on 'SET_LED RED=1': missing LED"),
            (
                "SET_LED LED=chamber",
                "The value 'chamber' is not valid for LED. Options: 'toolhead'",
            ),
            (
                "SET_LED LED=toolhead RED=2",
                "Error on 'SET_LED LED=toolhead RED=2': RED must have maximum of 1.0",
            ),
            (
                "SET_LED LED=toolhead INDEX=0",
                "Error on 'SET_LED LED=toolhead INDEX=0': INDEX must have minimum of 1",
            ),
            (
                "SET_LED LED=toolhead INDEX=4",
                "Error on 'SET_LED LED=toolhead INDEX=4': INDEX must have maximum of 3",
            ),
        ],
    )
    .await;

    assert_eq!(
        field(&bench, LIGHT, "color_data"),
        json!([warm, blue, warm])
    );

    let settings = field(&bench, "configfile", "settings");

    assert_eq!(settings[LIGHT]["chain_count"], 3);
    assert_eq!(settings["respond"]["default_prefix"], "echo:");
}

#[tokio::test]
async fn the_help_lists_the_commands_klipper_has_help_for() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let help = client.call("gcode/help", json!({})).await.unwrap();

    for (name, words) in [
        ("SAVE_CONFIG", "Overwrite config file and restart"),
        ("SET_VELOCITY_LIMIT", "Set printer velocity limits"),
        ("SET_PRESSURE_ADVANCE", "Set pressure advance parameters"),
        ("RESPOND", "Echo the message prepended with a prefix"),
        ("SET_LED", "Set the color of an LED"),
    ] {
        assert_eq!(help[name], words);
    }

    for name in ["M114", "M115", "M118"] {
        assert_eq!(help.get(name), None, "{name}");
    }
}
