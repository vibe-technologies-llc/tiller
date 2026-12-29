use serde_json::{Value, json};
use tiller_client::{
    Action, Bisect, ByHand, ByHandDeed, Degrees, MeshDeed, MeshPoint, Offer, Phase, ProbeWay,
    Reason, Session, SessionOptions, Units,
};
use tiller_protocol::calls::server::ClientKind;

use super::{Bench, NOW};

fn status_without_probe(manual_probe: &Value) -> Value {
    json!({
        "webhooks": {"state": "ready", "state_message": ""},
        "toolhead": {"homed_axes": "xyz", "axis_minimum": [0, 0, -2, 0], "axis_maximum": [235, 235, 250, 0]},
        "configfile": {
            "settings": {
                "bed_mesh": {
                    "mesh_min": [15.0, 15.0],
                    "mesh_max": [220.0, 220.0],
                    "probe_count": [3, 3]
                }
            }
        },
        "bed_mesh": {
            "profile_name": "",
            "mesh_min": [0.0, 0.0],
            "mesh_max": [0.0, 0.0],
            "probed_matrix": [[]],
            "mesh_matrix": [[]],
            "profiles": {}
        },
        "manual_probe": manual_probe
    })
}

fn active_probe(z: f64, lower: Option<f64>, upper: Option<f64>) -> Value {
    json!({
        "is_active": true,
        "z_position": z,
        "z_position_lower": lower,
        "z_position_upper": upper
    })
}

fn inactive_probe() -> Value {
    json!({
        "is_active": false,
        "z_position": null,
        "z_position_lower": null,
        "z_position_upper": null
    })
}

#[test]
fn nothing_active_refuses_every_manual_probe_action_without_a_question() {
    let bench = Bench::live(status_without_probe(&inactive_probe()));

    let shown = ByHand::of(&bench.session);

    assert!(!shown.is_active);
    assert_eq!(shown.height, "–");
    assert_eq!(shown.lower, None);
    assert_eq!(shown.upper, None);
    assert_eq!(shown.point, None);
    assert_eq!(
        shown.shared_refusal.as_deref(),
        Some("No manual Z probe is running")
    );

    for deed in [
        ByHandDeed::Move { millimetres: -0.1 },
        ByHandDeed::Bisect(Bisect::DownHalf),
        ByHandDeed::Bisect(Bisect::UpHalf),
        ByHandDeed::Accept,
        ByHandDeed::Abort,
    ] {
        assert_eq!(
            bench.session.offer(&Action::ByHand(deed)),
            Offer::Refused(Reason::NoManualProbe)
        );
    }
}

#[test]
fn begun_elsewhere_and_after_a_reconnect_shows_klippers_state_without_guessing_the_command() {
    let mut bench = Bench::live(status_without_probe(&active_probe(
        0.125,
        Some(0.05),
        Some(0.2),
    )));

    let shown = ByHand::of(&bench.session);

    assert!(shown.is_active);
    assert!(!shown.is_old);
    assert_eq!(shown.height, "0.125 mm");
    assert_eq!(shown.lower.as_deref(), Some("0.050 mm"));
    assert_eq!(shown.upper.as_deref(), Some("0.200 mm"));
    assert_eq!(shown.point, None);
    assert_eq!(shown.shared_refusal, None);
    assert_eq!(shown.lower_steps.len(), 4);
    assert_eq!(shown.raise_steps.len(), 4);

    for deed in [
        ByHandDeed::Move { millimetres: -1.0 },
        ByHandDeed::Move { millimetres: -0.1 },
        ByHandDeed::Move { millimetres: -0.05 },
        ByHandDeed::Move { millimetres: -0.01 },
        ByHandDeed::Move { millimetres: 0.01 },
        ByHandDeed::Bisect(Bisect::DownHalf),
        ByHandDeed::Bisect(Bisect::UpHalf),
        ByHandDeed::Bisect(Bisect::DownFull),
        ByHandDeed::Bisect(Bisect::UpFull),
        ByHandDeed::Accept,
        ByHandDeed::Abort,
    ] {
        assert_eq!(bench.session.offer(&Action::ByHand(deed)), Offer::Ready);
    }

    bench.session.closed();

    assert_eq!(bench.session.phase(), Phase::Offline);

    let offline = ByHand::of(&bench.session);

    assert!(offline.is_active);
    assert!(offline.is_old);
    assert_eq!(
        offline.shared_refusal.as_deref(),
        Some("Not connected to the printer")
    );
    assert!(bench.session.next_frame().is_none());

    bench.session.opened(NOW);
    bench.converse();

    let back = ByHand::of(&bench.session);

    assert!(back.is_active);
    assert!(!back.is_old);
    assert_eq!(back.height, "0.125 mm");
    assert_eq!(back.point, None);
    assert_eq!(back.shared_refusal, None);
}

#[test]
fn two_quick_presses_send_two_moves_in_order_without_changing_what_is_offered() {
    let mut bench = Bench::live(status_without_probe(&active_probe(1.0, None, None)));

    let first = Action::ByHand(ByHandDeed::Move { millimetres: -0.1 });
    let second = Action::ByHand(ByHandDeed::Bisect(Bisect::DownHalf));

    assert!(first.adds_up());
    assert!(second.adds_up());
    assert!(!Action::ByHand(ByHandDeed::Accept).adds_up());
    assert!(!Action::ByHand(ByHandDeed::Abort).adds_up());

    bench.session.press(NOW, &first, None).unwrap();

    assert_eq!(bench.session.offer(&second), Offer::Ready);

    bench.session.press(NOW, &second, None).unwrap();

    let first_frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let second_frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first_frame["params"]["script"], json!("TESTZ Z=-0.1"));
    assert_eq!(second_frame["params"]["script"], json!("TESTZ Z=-"));
}

#[test]
fn giving_up_a_failed_move_and_a_shutdown_all_end_the_manual_probe() {
    let mut bench = Bench::live(status_without_probe(&active_probe(0.5, None, Some(1.0))));

    bench
        .session
        .press(NOW, &Action::ByHand(ByHandDeed::Abort), None)
        .unwrap();

    let frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(frame["params"]["script"], json!("ABORT"));

    bench.report(&json!({"manual_probe": inactive_probe()}));

    assert!(!ByHand::of(&bench.session).is_active);

    bench.report(&json!({"manual_probe": active_probe(0.2, None, None)}));

    assert!(ByHand::of(&bench.session).is_active);

    bench
        .session
        .press(
            NOW,
            &Action::ByHand(ByHandDeed::Move { millimetres: -10.0 }),
            None,
        )
        .unwrap();

    let failed: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "id": failed["id"],
        "error": {"code": 400, "message": "Move out of range: 15.000 15.000 -9.800 [0.000]"}
    }));
    bench.report(&json!({"manual_probe": inactive_probe()}));

    assert!(!ByHand::of(&bench.session).is_active);

    bench.report(&json!({"manual_probe": active_probe(0.2, None, None)}));

    assert!(ByHand::of(&bench.session).is_active);

    bench.report(&json!({
        "webhooks": {"state": "shutdown", "state_message": "Shutdown due to M112"}
    }));

    let shut_down = ByHand::of(&bench.session);

    assert!(!shut_down.is_active);
    assert_eq!(
        shut_down.shared_refusal.as_deref(),
        Some("Klipper has shut down. Restart it first")
    );
}

#[test]
fn measuring_without_a_probe_explains_by_hand_and_counts_points_as_they_are_accepted() {
    let mut bench = Bench::live(status_without_probe(&inactive_probe()));

    let measure = MeshDeed::Measure {
        profile: MeshDeed::USUAL_PROFILE.to_owned(),
        way: ProbeWay::Usual,
    };
    let question = bench.question(measure.clone()).unwrap();

    assert!(!question.consequence.contains("console"));
    assert!(!question.consequence.contains("TESTZ"));
    assert!(question.consequence.contains("9 points"));

    let (id, script) = bench.press(measure);

    assert_eq!(script, "BED_MESH_CALIBRATE PROFILE=default");

    bench.says("// Starting manual Z probe. Use TESTZ to adjust position.\n// Finish with ACCEPT or ABORT command.");
    bench.report(&json!({"manual_probe": active_probe(5.0, None, None)}));
    bench.answer(&id, &json!("ok"));

    let first = ByHand::of(&bench.session);

    assert!(first.is_active);
    assert_eq!(
        first.point,
        Some(MeshPoint {
            current: 1,
            total: 9
        })
    );
    assert_eq!(
        first.bar_summary(),
        "Manual Z probe · Point 1 of 9 · 5.000 mm"
    );

    bench.says("// Starting manual Z probe. Use TESTZ to adjust position.\n// Finish with ACCEPT or ABORT command.");
    bench.report(&json!({"manual_probe": active_probe(5.0, None, None)}));

    assert_eq!(
        ByHand::of(&bench.session).point,
        Some(MeshPoint {
            current: 2,
            total: 9
        })
    );

    bench.report(&json!({"manual_probe": inactive_probe()}));

    assert_eq!(ByHand::of(&bench.session).point, None);
}

#[test]
fn the_way_to_the_next_point_keeps_the_card_and_the_count_until_the_mesh_ends() {
    let started = "// Starting manual Z probe. Use TESTZ to adjust position.";
    let mut bench = Bench::live(status_without_probe(&inactive_probe()));

    let (id, _) = bench.press(MeshDeed::Measure {
        profile: MeshDeed::USUAL_PROFILE.to_owned(),
        way: ProbeWay::Usual,
    });

    bench.says(started);
    bench.report(&json!({"manual_probe": active_probe(5.0, None, None)}));
    bench.answer(&id, &json!("ok"));

    let accept = |bench: &mut Bench| {
        bench
            .session
            .press(NOW, &Action::ByHand(ByHandDeed::Accept), None)
            .unwrap();

        let frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

        bench.report(&json!({"manual_probe": inactive_probe()}));
        frame["id"].clone()
    };

    let first_accept = accept(&mut bench);

    let on_the_way = ByHand::of(&bench.session);

    assert!(on_the_way.is_active);
    assert_eq!(on_the_way.height, "–");
    assert_eq!(on_the_way.point.unwrap().current, 1);
    assert_eq!(
        on_the_way.shared_refusal.as_deref(),
        Some(ByHand::ON_THE_WAY)
    );

    bench.says(started);
    bench.report(&json!({"manual_probe": active_probe(5.0, None, None)}));

    bench.answer(&first_accept, &json!("ok"));

    let second = ByHand::of(&bench.session);

    assert_eq!(second.point.unwrap().current, 2);
    assert_eq!(second.shared_refusal, None);

    accept(&mut bench);
    bench.says("!! Manual probe failed! Use TESTZ commands to position the");
    bench.report(&json!({"manual_probe": inactive_probe()}));

    assert!(!ByHand::of(&bench.session).is_active);
    assert_eq!(ByHand::of(&bench.session).point, None);
}

#[test]
fn heights_stay_metric_in_millimetres_even_with_fahrenheit_chosen() {
    let mut options = SessionOptions::new("test", "1", ClientKind::Other);

    options.reads_the_settings = true;

    let mut session = Session::new(options);

    session.opened(NOW);

    let status = status_without_probe(&active_probe(0.125, Some(0.05), Some(0.2)));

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
                "value": {
                    "units": {
                        "temperature": "fahrenheit"
                    }
                }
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

    let shown = ByHand::of(&session);

    assert_eq!(shown.height, "0.125 mm");
    assert_eq!(shown.lower.as_deref(), Some("0.050 mm"));
    assert_eq!(shown.upper.as_deref(), Some("0.200 mm"));
}
