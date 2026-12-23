use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::SessionOptions;
use tiller_protocol::calls::server::ClientKind;

use super::*;

const PRINTER: &str = "Bench";

pub fn a_session_of(macros: &Value) -> Session {
    a_session(macros, "standby")
}

fn a_session(macros: &Value, job: &str) -> Session {
    let mut status = json!({
        "webhooks": {"state": "ready", "state_message": "Printer is ready"},
        "toolhead": {"homed_axes": "", "extruder": "extruder"},
        "extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0},
        "heater_bed": {"temperature": 20.0, "target": 0.0, "power": 0.0},
        "print_stats": {"state": job, "filename": "benchy.gcode"},
        "pause_resume": {"is_paused": job == "paused"},
        "virtual_sdcard": {"progress": 0.25, "is_active": job == "printing"},
        "configfile": {"settings": {
            "extruder": {"min_temp": 0, "max_temp": 260},
            "heater_bed": {"min_temp": 0, "max_temp": 110}
        }}
    });

    for (section, gcode) in macros.as_object().unwrap() {
        status[section] = json!({});
        status["configfile"]["settings"][section.to_lowercase()] = json!({"gcode": gcode});
    }

    let mut session = Session::new(SessionOptions::new("test", "0", ClientKind::Desktop));

    session.opened(Duration::from_secs(1));

    while let Some(frame) = session.next_frame() {
        let request: Value = serde_json::from_str(&frame).unwrap();
        let result = match request["method"].as_str().unwrap() {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready", "moonraker_version": "0"
            }),
            "printer.info" => json!({"state": "ready", "state_message": "", "hostname": PRINTER}),

            "printer.objects.list" => {
                json!({"objects": status.as_object().unwrap().keys().collect::<Vec<_>>()})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": status}),
            "server.connection.identify" => json!({"connection_id": 1}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.files.metadata" => json!({"filename": "benchy.gcode"}),
            _ => json!({}),
        };

        let answer = json!({"jsonrpc": "2.0", "id": request["id"], "result": result});

        session
            .received(Duration::from_secs(1), &answer.to_string())
            .unwrap();
    }

    assert_eq!(session.phase(), Phase::Live);

    session
}

fn proposed(session: &Session, deed: &Deed) -> Result<Proposal, String> {
    Ground::of(deed, session, true).map(|ground| ground.proposal)
}

fn a_file(root: Root, path: &str, text: &str) -> Deed {
    Deed::WriteFile {
        root,
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

fn gcode(text: &str) -> Deed {
    Deed::RunGcode {
        text: text.to_owned(),
    }
}

#[test]
fn preheating_is_one_question_that_shows_both_commands() {
    let session = a_session_of(&json!({}));
    let proposal = proposed(
        &session,
        &Deed::Preheat {
            nozzle: Some(215.0),
            bed: Some(60.0),
        },
    )
    .unwrap();

    assert_eq!(
        proposal.title,
        "Preheat the nozzle to 215 °C and the bed to 60 °C?"
    );
    assert_eq!(
        proposal.script.unwrap(),
        "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=215\n\
         SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=60"
    );
    assert_eq!(proposal.orders.len(), 2);
}

#[test]
fn a_yes_hands_on_the_question_the_app_itself_would_ask() {
    let session = a_session(&json!({}), "printing");

    let cancelling = proposed(&session, &Deed::Cancel).unwrap();
    let pausing = proposed(&session, &Deed::Pause).unwrap();

    let question = session.offer(&Action::Cancel).question().cloned();

    assert_eq!(cancelling.title, question.as_ref().unwrap().title);
    assert_eq!(
        cancelling.orders,
        [Order::Press {
            action: Action::Cancel,
            question
        }]
    );
    assert_eq!(
        pausing.orders,
        [Order::Press {
            action: Action::Pause,
            question: None
        }]
    );
}

#[test]
fn nothing_goes_beyond_what_the_printer_allows_or_has() {
    let session = a_session_of(&json!({"gcode_macro _HIDDEN": "G28", "gcode_macro LOAD": "G28"}));
    let refused = [
        Deed::Preheat {
            nozzle: Some(300.0),
            bed: None,
        },
        Deed::SetTemperature {
            heater: "chamber".to_owned(),
            celsius: 40.0,
        },
        Deed::SetTemperature {
            heater: "extruder".to_owned(),
            celsius: f64::NAN,
        },
        Deed::RunMacro {
            name: "_HIDDEN".to_owned(),
            parameters: Vec::new(),
        },
        Deed::RunMacro {
            name: "G28".to_owned(),
            parameters: Vec::new(),
        },
        Deed::RunMacro {
            name: "LOAD".to_owned(),
            parameters: vec![("SPEED".to_owned(), "5".to_owned())],
        },
        Deed::Start {
            file: "../config/printer.cfg".to_owned(),
        },
        Deed::Pause,
    ];

    for deed in refused {
        assert!(proposed(&session, &deed).is_err(), "{deed:?}");
    }
}

#[test]
fn a_macro_is_shown_with_what_it_does_and_refused_if_that_is_never_offered() {
    let session = a_session_of(&json!({
        "gcode_macro LOAD": "M109 S{params.TEMP|default(215)}",
        "gcode_macro TUNE": "PID\nSAVE_CONFIG"
    }));
    let run = |name: &str, parameters| Deed::RunMacro {
        name: name.to_owned(),
        parameters,
    };
    let with = |value: &str| vec![("temp".to_owned(), value.to_owned())];

    let loading = proposed(&session, &run("load", with("230"))).unwrap();
    let tuning = proposed(&session, &run("TUNE", Vec::new())).unwrap_err();

    assert_eq!(loading.title, "Run LOAD?");
    assert_eq!(loading.script.as_deref(), Some("LOAD TEMP=230"));
    assert!(loading.behind.unwrap().starts_with("M109"));
    assert!(
        tuning.contains("SAVE_CONFIG") && tuning.contains("TUNE"),
        "{tuning}"
    );
    assert!(proposed(&session, &run("LOAD", with("SAVE_CONFIG"))).is_err());
    assert!(proposed(&session, &run("LOAD", with("5\nG28"))).is_err());
}

#[test]
fn gcode_as_text_needs_its_switch_and_an_idle_printer() {
    let idle = a_session_of(&json!({}));
    let printing = a_session(&json!({}), "printing");
    let deed = gcode("G28 X\nG1 X10 F600");

    let shown = proposed(&idle, &deed).unwrap();

    assert_eq!(shown.script.as_deref(), Some("G28 X\nG1 X10 F600"));
    assert_eq!(
        Ground::of(&deed, &idle, false),
        Err(NOT_WITHOUT_THE_SWITCH.to_owned())
    );
    assert!(Ground::of(&a_file(Root::Gcodes, "a.gcode", "G28"), &idle, false).is_err());
    assert!(proposed(&printing, &deed).is_err());

    for text in ["", "M112", "SAVE_CONFIG", "G28 \u{200b}X", "G28\u{1b}[2J"] {
        assert!(proposed(&idle, &gcode(text)).is_err(), "{text:?}");
    }
}

#[test]
fn a_new_file_stays_in_its_root_and_configuration_holds_only_macros() {
    let session = a_session_of(&json!({}));
    let macros = "# mine\n[gcode_macro HELLO]\ngcode:\n  M117 Hello\n";

    assert!(proposed(&session, &a_file(Root::Gcodes, "tests/cube.gcode", "G28\n")).is_ok());
    assert!(proposed(&session, &a_file(Root::Config, "hello.cfg", macros)).is_ok());

    let refused = [
        a_file(Root::Gcodes, "../a.gcode", "G28"),
        a_file(Root::Gcodes, "/a.gcode", "G28"),
        a_file(Root::Gcodes, ".hidden/a.gcode", "G28"),
        a_file(Root::Gcodes, "a\\b.gcode", "G28"),
        a_file(Root::Gcodes, "a\".gcode", "G28"),
        a_file(Root::Gcodes, "a.sh", "G28"),
        a_file(Root::Gcodes, "a.gcode", "G28\nSAVE_CONFIG"),
        a_file(Root::Gcodes, "a.gcode", &"G28\n".repeat(LARGEST_FILE)),
        a_file(Root::Config, "a.cfg", "[extruder]\nmax_temp: 400"),
        a_file(
            Root::Config,
            "a.cfg",
            &format!("{macros}\n[extruder]\nmax_temp: 400"),
        ),
        a_file(Root::Config, "a.cfg", &format!("{macros}\n#*# [bed_mesh]")),
        a_file(Root::Config, "a.cfg", "gcode: G28"),
    ];

    for deed in refused {
        assert!(proposed(&session, &deed).is_err(), "{deed:?}");
    }
}
