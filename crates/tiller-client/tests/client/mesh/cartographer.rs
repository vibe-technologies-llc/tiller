use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, ByHandDeed, CartographerCalibration, CartographerDeed, CartographerKind,
    CartographerReason, CartographerStepKind, CartographerStepState, Degrees, Offer, Phase,
    Question, Reason, Session, SessionOptions, Topic, Units,
};
use tiller_protocol::calls::server::ClientKind;

use super::{Bench, NOW};

fn cartographer_status() -> Value {
    json!({
        "webhooks": {"state": "ready", "state_message": ""},
        "print_stats": {"filename": "", "state": "standby"},
        "pause_resume": {"is_paused": false},
        "toolhead": {
            "homed_axes": "",
            "extruder": "extruder",
            "axis_minimum": [0, 0, -2, 0],
            "axis_maximum": [235, 235, 250, 0]
        },
        "extruder": {"temperature": 25.0, "target": 0.0},
        "heater_bed": {"temperature": 25.0, "target": 0.0},
        "configfile": {
            "settings": {
                "cartographer": {"mcu": "cartographer", "x_offset": 0.0, "y_offset": 21.1},
                "cartographer touch": {"unsafe_max_touch_temperature": 150},
                "bed_mesh": {
                    "mesh_min": [15.0, 15.0],
                    "mesh_max": [220.0, 220.0],
                    "probe_count": [5, 5],
                    "zero_reference_position": [117.5, 117.5]
                }
            },
            "save_config_pending": false,
            "save_config_pending_items": {}
        },
        "bed_mesh": {
            "profile_name": "",
            "mesh_min": [0.0, 0.0],
            "mesh_max": [0.0, 0.0],
            "probed_matrix": [[]],
            "mesh_matrix": [[]],
            "profiles": {}
        },
        "cartographer": {
            "scan": {"current_model": "none", "models": "", "last_z_result": null},
            "touch": {"current_model": "none", "models": "", "last_z_result": null}
        },
        "manual_probe": {
            "is_active": false,
            "z_position": null,
            "z_position_lower": null,
            "z_position_upper": null
        }
    })
}

fn press_cartographer(bench: &mut Bench, deed: CartographerDeed) -> (Value, String) {
    let action = Action::Cartographer(deed);
    let question = bench.session.offer(&action).question().cloned();

    bench
        .session
        .press(NOW, &action, question.as_ref())
        .unwrap();

    let frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let script = frame["params"]["script"].as_str().unwrap().to_owned();

    (frame["id"].clone(), script)
}

fn offer_cartographer(bench: &Bench, deed: CartographerDeed) -> Offer {
    bench.session.offer(&Action::Cartographer(deed))
}

fn question_of(bench: &Bench, deed: CartographerDeed) -> Option<Question> {
    offer_cartographer(bench, deed).question().cloned()
}

fn reason_of(bench: &Bench, deed: CartographerDeed) -> Option<Reason> {
    offer_cartographer(bench, deed).reason().cloned()
}

fn step(
    view: &CartographerCalibration,
    kind: CartographerStepKind,
) -> &tiller_client::CartographerStep {
    view.steps.iter().find(|step| step.kind == kind).unwrap()
}

#[test]
fn scripts_match_plugin_commands_byte_for_byte_and_never_send_save_config() {
    let mut bench = Bench::live(cartographer_status());

    let (_, scan_unhomed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    );

    assert_eq!(
        scan_unhomed,
        "G28 X Y\nCARTOGRAPHER_SCAN_CALIBRATE MODEL=default METHOD=manual"
    );
    assert!(!scan_unhomed.contains("G28\n"));
    assert!(!scan_unhomed.contains("G28 Z"));
    assert!(!scan_unhomed.contains("SAVE_CONFIG"));

    let mut bench = Bench::live(cartographer_status());

    let (_, touch_unhomed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "Warm".to_owned(),
            start: None,
            max: None,
        },
    );

    assert_eq!(
        touch_unhomed,
        "G28 X Y\nCARTOGRAPHER_TOUCH_CALIBRATE MODEL=warm"
    );
    assert!(!touch_unhomed.contains("SAVE_CONFIG"));

    let mut status = cartographer_status();

    status["toolhead"]["homed_axes"] = json!("xy");
    status["cartographer"]["touch"] =
        json!({"current_model": "default", "models": "default, warm"});
    status["cartographer"]["scan"] = json!({"current_model": "default", "models": "default, warm"});

    let mut bench = Bench::live(status.clone());

    let (_, scan_xy_homed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    );

    assert_eq!(
        scan_xy_homed,
        "CARTOGRAPHER_SCAN_CALIBRATE MODEL=default METHOD=manual"
    );

    let mut bench = Bench::live(status.clone());

    let (_, touch_range) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: Some(5000),
            max: Some(7500),
        },
    );

    assert_eq!(
        touch_range,
        "CARTOGRAPHER_TOUCH_CALIBRATE MODEL=default START=5000 MAX=7500"
    );

    let mut bench = Bench::live(status.clone());

    let (_, scan_by_touch_z_unhomed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        },
    );

    assert_eq!(
        scan_by_touch_z_unhomed,
        "CARTOGRAPHER_TOUCH_HOME\nCARTOGRAPHER_SCAN_CALIBRATE MODEL=default METHOD=touch"
    );

    let mut unhomed_xyz = status.clone();

    unhomed_xyz["toolhead"]["homed_axes"] = json!("");

    let mut bench = Bench::live(unhomed_xyz);

    let (_, scan_by_touch_xyz_unhomed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        },
    );

    assert_eq!(
        scan_by_touch_xyz_unhomed,
        "G28 X Y\nCARTOGRAPHER_TOUCH_HOME\nCARTOGRAPHER_SCAN_CALIBRATE MODEL=default METHOD=touch"
    );

    status["toolhead"]["homed_axes"] = json!("xyz");

    let mut bench = Bench::live(status);

    let (_, scan_by_touch_homed) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        },
    );

    assert_eq!(
        scan_by_touch_homed,
        "CARTOGRAPHER_SCAN_CALIBRATE MODEL=default METHOD=touch"
    );
}

#[test]
fn model_management_scripts_match_plugin_commands_byte_for_byte() {
    let mut status = cartographer_status();

    status["cartographer"]["scan"] = json!({"current_model": "default", "models": "default, warm"});
    status["cartographer"]["touch"] =
        json!({"current_model": "default", "models": "default, warm"});

    let mut bench = Bench::live(status);

    let (_, load_scan) = press_cartographer(
        &mut bench,
        CartographerDeed::LoadModel {
            kind: CartographerKind::Scan,
            model: "Warm".to_owned(),
        },
    );
    let (_, remove_scan) = press_cartographer(
        &mut bench,
        CartographerDeed::RemoveModel {
            kind: CartographerKind::Scan,
            model: "warm".to_owned(),
        },
    );
    let (_, load_touch) = press_cartographer(
        &mut bench,
        CartographerDeed::LoadModel {
            kind: CartographerKind::Touch,
            model: "warm".to_owned(),
        },
    );
    let (_, remove_touch) = press_cartographer(
        &mut bench,
        CartographerDeed::RemoveModel {
            kind: CartographerKind::Touch,
            model: "warm".to_owned(),
        },
    );

    assert_eq!(load_scan, "CARTOGRAPHER_SCAN_MODEL LOAD=warm");
    assert_eq!(remove_scan, "CARTOGRAPHER_SCAN_MODEL REMOVE=warm");
    assert_eq!(load_touch, "CARTOGRAPHER_TOUCH_MODEL LOAD=warm");
    assert_eq!(remove_touch, "CARTOGRAPHER_TOUCH_MODEL REMOVE=warm");
}

#[test]
fn unhomed_questions_name_homing_motion_limit_and_non_default_rule() {
    let mut status = cartographer_status();

    status["cartographer"]["touch"] = json!({"current_model": "default", "models": "default"});

    let bench = Bench::live(status);

    let scan_unhomed = question_of(
        &bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    )
    .unwrap();
    let touch_unhomed = question_of(
        &bench,
        CartographerDeed::CalibrateTouch {
            model: "warm".to_owned(),
            start: Some(5000),
            max: Some(7500),
        },
    )
    .unwrap();
    let scan_by_touch_unhomed = question_of(
        &bench,
        CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        },
    )
    .unwrap();

    assert!(
        scan_unhomed
            .consequence
            .starts_with("X and Y are homed first.")
    );
    assert!(scan_unhomed.consequence.contains("0.1 mm above the bed"));
    assert!(scan_unhomed.consequence.contains("paper"));
    assert!(scan_unhomed.consequence.contains("up and down by itself"));
    assert!(
        touch_unhomed
            .consequence
            .starts_with("X and Y are homed first.")
    );
    assert!(touch_unhomed.consequence.contains("150 °C"));
    assert!(touch_unhomed.consequence.contains("5000 to 7500"));
    assert!(
        touch_unhomed
            .consequence
            .contains("Only default is loaded when Klipper starts.")
    );
    assert!(
        scan_by_touch_unhomed
            .consequence
            .starts_with("X and Y are homed first, and Z is homed by touch.")
    );
    assert!(scan_by_touch_unhomed.consequence.contains("150 °C"));
}

#[test]
fn homed_and_model_questions_omit_homing_and_ask_only_on_remove() {
    let mut status = cartographer_status();

    status["toolhead"]["homed_axes"] = json!("xyz");
    status["cartographer"]["scan"] = json!({"current_model": "default", "models": "default, warm"});
    status["cartographer"]["touch"] = json!({"current_model": "default", "models": "default"});

    let bench = Bench::live(status);

    let scan_homed = question_of(
        &bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    )
    .unwrap();
    let touch_homed = question_of(
        &bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        },
    )
    .unwrap();
    let scan_by_touch_homed = question_of(
        &bench,
        CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        },
    )
    .unwrap();

    assert!(!scan_homed.consequence.contains("homed"));
    assert!(
        scan_homed
            .consequence
            .contains("scan model default is replaced")
    );
    assert!(!touch_homed.consequence.contains("homed"));
    assert!(
        touch_homed
            .consequence
            .contains("touch model default is replaced")
    );
    assert!(!scan_by_touch_homed.consequence.contains("homed"));
    assert_eq!(
        question_of(
            &bench,
            CartographerDeed::LoadModel {
                kind: CartographerKind::Scan,
                model: "warm".to_owned(),
            },
        ),
        None
    );

    let remove_question = question_of(
        &bench,
        CartographerDeed::RemoveModel {
            kind: CartographerKind::Scan,
            model: "warm".to_owned(),
        },
    )
    .unwrap();

    assert_eq!(remove_question.title, "Remove the scan model warm?");
    assert!(
        remove_question
            .consequence
            .contains("configuration is saved")
    );
}

#[test]
fn refusals_cover_printing_paused_temperatures_prerequisites_manual_probe_and_other_probes() {
    let scan = CartographerDeed::CalibrateScanByHand {
        model: "default".to_owned(),
    };
    let touch = CartographerDeed::CalibrateTouch {
        model: "default".to_owned(),
        start: None,
        max: None,
    };
    let scan_by_touch = CartographerDeed::CalibrateScanByTouch {
        model: "default".to_owned(),
    };
    let load = CartographerDeed::LoadModel {
        kind: CartographerKind::Scan,
        model: "warm".to_owned(),
    };
    let remove = CartographerDeed::RemoveModel {
        kind: CartographerKind::Scan,
        model: "warm".to_owned(),
    };

    let mut status = cartographer_status();

    status["cartographer"]["scan"] = json!({"current_model": "default", "models": "default, warm"});
    status["cartographer"]["touch"] = json!({"current_model": "none", "models": ""});

    let bench = Bench::live(status.clone());

    assert_eq!(
        reason_of(&bench, scan_by_touch.clone()),
        Some(CartographerReason::NoTouchModel.into())
    );

    status["cartographer"]["touch"] = json!({"current_model": "default", "models": "default"});

    let mut printing = status.clone();

    printing["print_stats"]["state"] = json!("printing");

    let printing_bench = Bench::live(printing);

    for deed in [&scan, &touch, &scan_by_touch, &load, &remove] {
        assert_eq!(
            reason_of(&printing_bench, deed.clone()),
            Some(Reason::Printing),
            "{deed:?}"
        );
    }

    let mut paused = status.clone();

    paused["print_stats"]["state"] = json!("paused");
    paused["pause_resume"]["is_paused"] = json!(true);

    let paused_bench = Bench::live(paused);

    for deed in [&scan, &touch, &scan_by_touch] {
        assert_eq!(
            reason_of(&paused_bench, deed.clone()),
            Some(Reason::PrintInTheWay),
            "{deed:?}"
        );
    }

    for deed in [&load, &remove] {
        assert_eq!(
            reason_of(&paused_bench, deed.clone()),
            Some(Reason::Printing),
            "{deed:?}"
        );
    }

    let mut hot_actual = status.clone();

    hot_actual["extruder"] = json!({"temperature": 153.0, "target": 0.0});

    let hot_actual_bench = Bench::live(hot_actual);

    assert!(offer_cartographer(&hot_actual_bench, scan.clone()).is_offered());

    for deed in [&touch, &scan_by_touch] {
        let words = reason_of(&hot_actual_bench, deed.clone())
            .unwrap()
            .to_string();

        assert!(words.contains("150 °C"), "{words}");
    }

    let mut wobble = status.clone();

    wobble["extruder"] = json!({"temperature": 151.5, "target": 150.0});

    let wobble_bench = Bench::live(wobble);

    assert!(offer_cartographer(&wobble_bench, touch.clone()).is_offered());
    assert!(offer_cartographer(&wobble_bench, scan_by_touch.clone()).is_offered());

    let mut hot_target = status.clone();

    hot_target["extruder"] = json!({"temperature": 25.0, "target": 151.0});

    let hot_target_bench = Bench::live(hot_target);

    for deed in [&touch, &scan_by_touch] {
        let words = reason_of(&hot_target_bench, deed.clone())
            .unwrap()
            .to_string();

        assert!(words.contains("150 °C"), "{words}");
        assert!(words.contains("target"), "{words}");
    }

    let mut custom_limit = status.clone();

    custom_limit["configfile"]["settings"]["cartographer touch"]["unsafe_max_touch_temperature"] =
        json!(130);
    custom_limit["extruder"] = json!({"temperature": 135.0, "target": 0.0});

    let custom_bench = Bench::live(custom_limit);
    let custom_words = reason_of(&custom_bench, touch.clone()).unwrap().to_string();

    assert!(custom_words.contains("130 °C"), "{custom_words}");
}

#[test]
fn refusals_cover_manual_probe_and_other_probes() {
    let scan = CartographerDeed::CalibrateScanByHand {
        model: "default".to_owned(),
    };
    let touch = CartographerDeed::CalibrateTouch {
        model: "default".to_owned(),
        start: None,
        max: None,
    };
    let scan_by_touch = CartographerDeed::CalibrateScanByTouch {
        model: "default".to_owned(),
    };

    let mut status = cartographer_status();

    status["cartographer"]["scan"] = json!({"current_model": "default", "models": "default, warm"});
    status["cartographer"]["touch"] = json!({"current_model": "default", "models": "default"});

    let mut manual_active = status.clone();

    manual_active["manual_probe"]["is_active"] = json!(true);

    let manual_bench = Bench::live(manual_active);

    for deed in [&scan, &touch, &scan_by_touch] {
        assert_eq!(
            reason_of(&manual_bench, deed.clone()),
            Some(CartographerReason::ManualProbeActive.into()),
            "{deed:?}"
        );
    }

    let mut scanner = status.clone();

    scanner.as_object_mut().unwrap().remove("cartographer");
    scanner["configfile"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("cartographer");
    scanner["configfile"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("cartographer touch");
    scanner["configfile"]["settings"]["scanner"] = json!({"x_offset": 0.0, "y_offset": 21.1});

    let scanner_bench = Bench::live(scanner);

    assert_eq!(CartographerCalibration::of(&scanner_bench.session), None);
    assert_eq!(
        reason_of(&scanner_bench, scan.clone()),
        Some(CartographerReason::LegacyScanner.into())
    );

    let mut ordinary = status;

    ordinary.as_object_mut().unwrap().remove("cartographer");
    ordinary["configfile"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("cartographer");
    ordinary["configfile"]["settings"]
        .as_object_mut()
        .unwrap()
        .remove("cartographer touch");
    ordinary["configfile"]["settings"]["probe"] = json!({"z_offset": 1.0});

    let ordinary_bench = Bench::live(ordinary);

    assert_eq!(CartographerCalibration::of(&ordinary_bench.session), None);
    assert_eq!(
        reason_of(&ordinary_bench, scan),
        Some(CartographerReason::NoCartographer.into())
    );
}

#[test]
fn scan_by_hand_moves_through_running_waiting_finishing_and_done_and_never_trusts_ok_alone() {
    let mut bench = Bench::live(cartographer_status());

    let initial = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        step(&initial, CartographerStepKind::ScanByHand).state,
        CartographerStepState::NotDone
    );

    let (start_id, _) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    );

    assert!(bench.session.take_changes().is_about(Topic::Mesh));

    let starting = CartographerCalibration::of(&bench.session).unwrap();

    assert!(starting.is_running);
    assert_eq!(
        step(&starting, CartographerStepKind::ScanByHand).state,
        CartographerStepState::Running
    );
    assert_eq!(
        reason_of(
            &bench,
            CartographerDeed::CalibrateTouch {
                model: "default".to_owned(),
                start: None,
                max: None,
            },
        ),
        Some(CartographerReason::CalibrationRunning.into())
    );

    bench.says("Triggering manual probe, please bring nozzle to 0.1mm above the bed");
    bench.answer(&start_id, &json!("ok"));
    bench.report(&json!({
        "toolhead": {"homed_axes": "xyz"},
        "manual_probe": {"is_active": true, "z_position": 240.0, "z_position_lower": null, "z_position_upper": null}
    }));

    let waiting = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        step(&waiting, CartographerStepKind::ScanByHand).state,
        CartographerStepState::WaitingForHand
    );

    bench
        .session
        .press(NOW, &Action::ByHand(ByHandDeed::Accept), None)
        .unwrap();

    let accept_frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let accept_id = accept_frame["id"].clone();

    bench.report(&json!({
        "manual_probe": {"is_active": false, "z_position": null, "z_position_lower": null, "z_position_upper": null}
    }));

    let finishing = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        step(&finishing, CartographerStepKind::ScanByHand).state,
        CartographerStepState::Running
    );

    bench.says(
        "Scan model 'default' has been saved for the current session.\n\
         The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer.",
    );
    bench.report(&json!({
        "cartographer": {
            "scan": {"current_model": "default", "models": "default", "last_z_result": null},
            "touch": {"current_model": "none", "models": "", "last_z_result": null}
        }
    }));
    bench.answer(&accept_id, &json!("ok"));

    let done = CartographerCalibration::of(&bench.session).unwrap();

    assert!(!done.is_running);
    assert_eq!(done.standing, None);
    assert_eq!(
        step(&done, CartographerStepKind::ScanByHand).state,
        CartographerStepState::Done
    );

    let mut bare_ok = Bench::live(cartographer_status());

    let (id, _) = press_cartographer(
        &mut bare_ok,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    );

    bare_ok.answer(&id, &json!("ok"));

    let silent = CartographerCalibration::of(&bare_ok.session).unwrap();

    assert_eq!(
        step(&silent, CartographerStepKind::ScanByHand).state,
        CartographerStepState::Failed
    );
    assert!(
        silent
            .standing
            .unwrap()
            .words
            .contains("without opening the manual Z probe")
    );
}

#[test]
fn touch_calibration_tracks_progress_success_and_no_threshold_failure_with_retry() {
    let mut bench = Bench::live(cartographer_status());

    let (fail_id, _) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        },
    );

    bench.says("Starting touch calibration (speed=2, range=500-5000)");
    bench.says("Screening 500: ✗ best=0.025mm (5 samples)");

    let running = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        step(&running, CartographerStepKind::Touch).state,
        CartographerStepState::Running
    );
    assert_eq!(
        step(&running, CartographerStepKind::Touch)
            .detail
            .as_deref(),
        Some("Screening 500: ✗ best=0.025mm (5 samples)")
    );

    bench.says(
        "Failed to find reliable threshold in range 500-5000.\n\
         Try increasing MAX:\n\
         <a class=\"command\">CARTOGRAPHER_TOUCH_CALIBRATE START=5000 MAX=7500</a>",
    );
    bench.answer(&fail_id, &json!("ok"));

    let failed = CartographerCalibration::of(&bench.session).unwrap();
    let touch_step = step(&failed, CartographerStepKind::Touch);

    assert_eq!(touch_step.state, CartographerStepState::Failed);
    assert_eq!(
        failed.standing.as_ref().unwrap().words,
        "Failed to find reliable threshold in range 500-5000."
    );
    assert_eq!(touch_step.button.label, "Try 5000–7500");
    assert_eq!(
        touch_step.button.action,
        Action::Cartographer(CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: Some(5000),
            max: Some(7500),
        })
    );

    let (ok_id, retry_script) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: Some(5000),
            max: Some(7500),
        },
    );

    assert_eq!(
        retry_script,
        "G28 X Y\nCARTOGRAPHER_TOUCH_CALIBRATE MODEL=default START=5000 MAX=7500"
    );

    bench.says("Threshold 5500 looks promising, verifying with 10 touch samples...");
    bench.says(
        "Touch model 'default' has been saved for the current session.\n\
         The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer.",
    );
    bench.report(&json!({
        "cartographer": {
            "scan": {"current_model": "none", "models": "", "last_z_result": null},
            "touch": {"current_model": "default", "models": "default", "last_z_result": null}
        }
    }));
    bench.answer(&ok_id, &json!("ok"));

    let done = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        step(&done, CartographerStepKind::Touch).state,
        CartographerStepState::Done
    );
    assert_eq!(done.standing, None);
}

#[test]
fn abort_lost_link_klipper_restart_and_begun_elsewhere_are_told_honestly() {
    let mut abort_bench = Bench::live(cartographer_status());

    let (id, _) = press_cartographer(
        &mut abort_bench,
        CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        },
    );

    abort_bench.says("Triggering manual probe, please bring nozzle to 0.1mm above the bed");
    abort_bench.answer(&id, &json!("ok"));
    abort_bench.report(&json!({
        "toolhead": {"homed_axes": "xyz"},
        "manual_probe": {"is_active": true, "z_position": 240.0}
    }));
    abort_bench
        .session
        .press(NOW, &Action::ByHand(ByHandDeed::Abort), None)
        .unwrap();
    abort_bench.report(&json!({
        "toolhead": {"homed_axes": "xy"},
        "manual_probe": {"is_active": false, "z_position": null}
    }));

    let aborted = CartographerCalibration::of(&abort_bench.session).unwrap();

    assert_eq!(
        step(&aborted, CartographerStepKind::ScanByHand).state,
        CartographerStepState::Failed
    );
    assert!(aborted.standing.unwrap().words.contains("aborted"));

    let mut drop_bench = Bench::live(cartographer_status());

    press_cartographer(
        &mut drop_bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        },
    );
    drop_bench.session.take_changes();
    drop_bench.session.closed();

    assert_eq!(drop_bench.session.phase(), Phase::Offline);
    assert!(drop_bench.session.take_changes().is_about(Topic::Mesh));

    let dropped = CartographerCalibration::of(&drop_bench.session).unwrap();

    assert!(dropped.is_old);
    assert_eq!(
        step(&dropped, CartographerStepKind::Touch).state,
        CartographerStepState::Failed
    );
    assert!(
        dropped
            .standing
            .unwrap()
            .words
            .contains("connection dropped")
    );
    assert_eq!(
        dropped.shared_refusal.as_deref(),
        Some("Not connected to the printer")
    );
}

#[test]
fn klipper_restart_and_begun_elsewhere_are_told_honestly() {
    let mut restart_bench = Bench::live(cartographer_status());

    press_cartographer(
        &mut restart_bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        },
    );
    restart_bench.session.take_changes();
    restart_bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_klippy_disconnected"
    }));

    assert!(restart_bench.session.take_changes().is_about(Topic::Mesh));

    let restarted = CartographerCalibration::of(&restart_bench.session).unwrap();

    assert_eq!(
        step(&restarted, CartographerStepKind::Touch).state,
        CartographerStepState::Failed
    );
    assert!(
        restarted
            .standing
            .unwrap()
            .words
            .contains("Klipper restarted")
    );

    let mut elsewhere_bench = Bench::live_after(
        cartographer_status(),
        vec![json!({
            "message": "Starting touch calibration (speed=2, range=500-5000)",
            "time": NOW.saturating_sub(Duration::from_secs(5)).as_secs_f64(),
            "type": "response"
        })],
    );

    let seen = CartographerCalibration::of(&elsewhere_bench.session).unwrap();

    assert!(seen.is_running);
    assert_eq!(
        step(&seen, CartographerStepKind::Touch).state,
        CartographerStepState::Running
    );
    assert!(seen.standing.unwrap().words.contains("Started elsewhere"));

    elsewhere_bench.says("Touch model 'default' has been saved for the current session.");
    elsewhere_bench.report(&json!({
        "cartographer": {
            "scan": {"current_model": "none", "models": "", "last_z_result": null},
            "touch": {"current_model": "default", "models": "default", "last_z_result": null}
        }
    }));

    let after = CartographerCalibration::of(&elsewhere_bench.session).unwrap();

    assert!(!after.is_running);
    assert_eq!(
        step(&after, CartographerStepKind::Touch).state,
        CartographerStepState::Done
    );
}

#[test]
fn unsaved_models_and_non_default_loaded_models_are_reported_with_save_config_action() {
    let mut status = cartographer_status();

    status["cartographer"]["scan"] = json!({"current_model": "warm", "models": "default, warm"});
    status["cartographer"]["touch"] = json!({"current_model": "default", "models": "default"});
    status["configfile"]["save_config_pending"] = json!(true);
    status["configfile"]["save_config_pending_items"] = json!({
        "cartographer scan_model warm": {"z_offset": "0.000"},
        "cartographer touch_model default": {"threshold": "1500"},
        "cartographer scan_model old": null
    });

    let mut bench = Bench::live(status);

    let view = CartographerCalibration::of_model(&bench.session, "warm").unwrap();

    assert_eq!(
        view.model_note,
        Some(CartographerCalibration::NON_DEFAULT_NOTE)
    );
    assert_eq!(
        view.scan_models.loaded_note,
        Some(CartographerCalibration::NON_DEFAULT_NOTE)
    );
    assert_eq!(view.touch_models.loaded_note, None);

    let unsaved = view.unsaved.as_ref().unwrap();

    assert!(unsaved.words.contains("scan model warm"));
    assert!(unsaved.words.contains("touch model default"));
    assert!(
        unsaved
            .words
            .contains("A restart brings back scan model old.")
    );
    assert!(
        unsaved
            .words
            .contains("Only default is loaded when Klipper starts.")
    );
    assert_eq!(unsaved.save.action, Action::SaveConfig);

    bench.session.take_changes();
    bench.report(&json!({"extruder": {"temperature": 160.0, "target": 0.0}}));

    assert!(bench.session.take_changes().is_about(Topic::Mesh));

    bench.report(&json!({"extruder": {"temperature": 161.0, "target": 0.0}}));

    assert!(!bench.session.take_changes().is_about(Topic::Mesh));

    let _ = [
        CartographerCalibration::example_uncalibrated(),
        CartographerCalibration::example_waiting_for_hand(),
        CartographerCalibration::example_running_touch(),
        CartographerCalibration::example_failed(),
        CartographerCalibration::example_ready_to_save(),
    ];
}

#[test]
fn touch_temperature_limit_uses_the_chosen_temperature_unit() {
    let mut options = SessionOptions::new("test", "1", ClientKind::Other);

    options.reads_the_settings = true;

    let mut session = Session::new(options);

    session.opened(NOW);

    let mut status = cartographer_status();

    status["extruder"] = json!({"temperature": 160.0, "target": 0.0});

    while let Some(frame) = session.next_frame() {
        let request: tiller_protocol::Request = serde_json::from_str(&frame).unwrap();
        let result = match request.method.as_str() {
            "server.info" => json!({"klippy_connected": true, "klippy_state": "ready"}),
            "printer.info" => json!({"state": "ready", "state_message": ""}),

            "printer.objects.list" => {
                json!({"objects": status.as_object().unwrap().keys().collect::<Vec<_>>()})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": status}),
            "server.database.get_item" => json!({
                "namespace": "tiller_settings",
                "value": {"units": {"temperature": "fahrenheit"}}
            }),
            _ => json!({}),
        };

        session
            .received(
                NOW,
                &json!({"jsonrpc": "2.0", "id": request.id, "result": result}).to_string(),
            )
            .unwrap();
    }

    assert_eq!(
        session.printer().units(),
        Units {
            degrees: Degrees::Fahrenheit,
            ..Units::default()
        }
    );

    let view = CartographerCalibration::of(&session).unwrap();
    let touch_step = step(&view, CartographerStepKind::Touch);

    assert!(touch_step.description.contains("302 °F"));
    assert!(
        touch_step
            .button
            .refusal
            .as_deref()
            .unwrap()
            .contains("302 °F")
    );
}

#[test]
fn out_of_order_console_confirmation_after_ok_still_reaches_done_or_failed() {
    let mut bench = Bench::live(cartographer_status());

    let (id, _) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        },
    );

    bench.answer(&id, &json!("ok"));

    assert_eq!(
        step(
            &CartographerCalibration::of(&bench.session).unwrap(),
            CartographerStepKind::Touch,
        )
        .state,
        CartographerStepState::Failed
    );

    bench.says(
        "Failed to find reliable threshold in range 500-5000.\n\
         Try increasing MAX:\n\
         <a class=\"command\">CARTOGRAPHER_TOUCH_CALIBRATE START=5000 MAX=7500</a>",
    );

    let failed = CartographerCalibration::of(&bench.session).unwrap();

    assert_eq!(
        failed.standing.as_ref().unwrap().words,
        "Failed to find reliable threshold in range 500-5000."
    );
    assert_eq!(
        step(&failed, CartographerStepKind::Touch).button.label,
        "Try 5000–7500"
    );

    let (ok_id, _) = press_cartographer(
        &mut bench,
        CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: Some(5000),
            max: Some(7500),
        },
    );

    bench.answer(&ok_id, &json!("ok"));
    bench.says("Touch model 'default' has been saved for the current session.");
    bench.report(&json!({
        "cartographer": {
            "scan": {"current_model": "none", "models": "", "last_z_result": null},
            "touch": {"current_model": "default", "models": "default", "last_z_result": null}
        }
    }));

    assert_eq!(
        step(
            &CartographerCalibration::of(&bench.session).unwrap(),
            CartographerStepKind::Touch,
        )
        .state,
        CartographerStepState::Done
    );
}
