use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, JobCard, Offer, Phase, Reason, Session, SessionError, SessionOptions,
    Ticket, Topic,
};
use tiller_protocol::{
    Request,
    calls::{printer::Acknowledged, server::ClientKind},
};

const NOW: Duration = Duration::from_secs(1_700_000_000);
const SCRIPT: &str = "printer.gcode.script";
const SAVE: &str = "tiller.printer.save_config";

struct Server {
    components: Vec<&'static str>,
    waiting: Value,
}

impl Server {
    fn ours() -> Self {
        Self {
            components: vec!["history", "tiller"],
            waiting: Value::Null,
        }
    }

    fn stock_moonraker() -> Self {
        Self {
            components: vec!["history"],
            waiting: Value::Null,
        }
    }

    fn session(&self) -> Session {
        let mut session = Session::new(SessionOptions::new("test", "1", ClientKind::Other));

        session.opened(NOW);
        self.converse(&mut session);
        session.take_changes();

        assert_eq!(session.phase(), Phase::Live);

        session
    }

    fn converse(&self, session: &mut Session) -> Vec<String> {
        let mut asked = Vec::new();

        while let Some(request) = next(session) {
            let answer = self.answer(&request.method);

            session
                .received(
                    NOW,
                    &json!({"jsonrpc": "2.0", "id": request.id, "result": answer}).to_string(),
                )
                .unwrap();
            asked.push(request.method);
        }

        asked
    }

    fn answer(&self, method: &str) -> Value {
        match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "gcode_move"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "configfile": {"settings": {
                    "stepper_z": {"endstop_pin": "^PA1", "position_endstop": 0.5}
                }},
                "gcode_move": {"homing_origin": [0.0, 0.0, -0.05, 0.0]},
                "print_stats": {"filename": "benchy.gcode", "state": "complete"}
            }}),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "tiller.power.waiting" => json!({"waiting": self.waiting}),
            _ => json!("ok"),
        }
    }
}

fn next(session: &mut Session) -> Option<Request> {
    Some(serde_json::from_str(&session.next_frame()?).unwrap())
}

fn hear(session: &mut Session, method: &str, params: &Value) {
    let frame = json!({"jsonrpc": "2.0", "method": method, "params": params});

    session.received(NOW, &frame.to_string()).unwrap();
}

fn print(session: &mut Session, state: &str) {
    hear(
        session,
        "notify_status_update",
        &json!([{"print_stats": {"filename": "benchy.gcode", "state": state}}, 2.0]),
    );

    while next(session).is_some() {}
}

fn refuse(session: &mut Session, request: &Request, words: &str) {
    let refusal = json!({
        "jsonrpc": "2.0",
        "id": request.id,
        "error": {"code": 503, "message": words}
    });

    session.received(NOW, &refusal.to_string()).unwrap();
}

fn agreed(session: &mut Session, action: &Action) -> Ticket<Acknowledged> {
    let question = session.offer(action).question().cloned();

    session.press(NOW, action, question.as_ref()).unwrap()
}

fn afterwards(session: &Session) -> Option<String> {
    JobCard::of(session, |_| 0)
        .unwrap()
        .afterwards
        .map(|afterwards| afterwards.words)
}

#[test]
fn nothing_that_saves_the_configuration_can_be_pressed_during_a_print() {
    for server in [Server::ours(), Server::stock_moonraker()] {
        let mut session = server.session();

        for action in [Action::SaveConfig, Action::KeepZOffset] {
            let agreed_to = session.offer(&action).question().cloned().unwrap();

            for state in ["printing", "paused"] {
                print(&mut session, state);

                assert_eq!(session.offer(&action), Offer::Refused(Reason::Printing));
                assert!(matches!(
                    session.press(NOW, &action, Some(&agreed_to)),
                    Err(SessionError::NotOffered(Reason::Printing))
                ));
                assert_eq!(session.next_frame(), None);
            }

            print(&mut session, "complete");
        }
    }
}

#[test]
fn tillerd_is_asked_to_save_and_a_stock_moonraker_is_sent_the_script() {
    let mut ours = Server::ours().session();
    let mut stock = Server::stock_moonraker().session();

    agreed(&mut ours, &Action::KeepZOffset);
    agreed(&mut stock, &Action::KeepZOffset);

    let asked = next(&mut ours).unwrap();
    let sent = next(&mut stock).unwrap();

    assert_eq!(asked.method, SAVE);
    assert_eq!(
        serde_json::to_value(&asked.params).unwrap(),
        json!({"z_offset": "endstop"})
    );
    assert_eq!(sent.method, SCRIPT);
    assert_eq!(
        serde_json::to_value(&sent.params).unwrap(),
        json!({"script": "Z_OFFSET_APPLY_ENDSTOP\nSAVE_CONFIG"})
    );
}

#[test]
fn klipper_leaving_to_restart_is_no_failure_but_a_refusal_is() {
    let mut session = Server::stock_moonraker().session();

    let saved = agreed(&mut session, &Action::SaveConfig);
    let request = next(&mut session).unwrap();

    refuse(&mut session, &request, "Klippy Disconnected");

    let refused = agreed(&mut session, &Action::SaveConfig);
    let request = next(&mut session).unwrap();

    refuse(&mut session, &request, "SAVE_CONFIG section conflicts");

    assert!(saved.outcome().unwrap().is_ok());
    assert!(matches!(
        refused.outcome().unwrap().as_ref(),
        Err(CallError::Refused(refusal)) if refusal.message == "SAVE_CONFIG section conflicts"
    ));
}

#[test]
fn a_shutdown_that_waits_is_shown_with_the_print_and_called_off_with_one_press() {
    let server = Server {
        waiting: json!({"change": "shutdown", "filename": "benchy.gcode"}),
        ..Server::ours()
    };
    let mut session = server.session();

    print(&mut session, "printing");

    assert_eq!(
        afterwards(&session).as_deref(),
        Some("The computer switches off after this print")
    );
    assert_eq!(session.offer(&Action::CallOffPower), Offer::Ready);

    session.press(NOW, &Action::CallOffPower, None).unwrap();

    assert_eq!(server.converse(&mut session), ["tiller.power.call_off"]);

    session.take_changes();
    hear(
        &mut session,
        "notify_tiller_power_waiting_changed",
        &json!([{"waiting": null}]),
    );

    assert!(session.take_changes().is_about(Topic::Power));
    assert_eq!(afterwards(&session), None);
    assert_eq!(
        session.offer(&Action::CallOffPower),
        Offer::Refused(Reason::NoPowerWaits)
    );
}

#[test]
fn one_that_begins_to_wait_is_heard_of_and_not_believed_once_the_link_is_gone() {
    let mut session = Server::ours().session();

    print(&mut session, "printing");
    hear(
        &mut session,
        "notify_tiller_power_waiting_changed",
        &json!([{"waiting": {"change": "reboot", "filename": "benchy.gcode"}}]),
    );

    assert_eq!(
        afterwards(&session).as_deref(),
        Some("The computer restarts after this print")
    );

    session.closed();

    assert_eq!(afterwards(&session), None);
}

#[test]
fn a_device_that_goes_off_after_the_print_is_named_beside_it_and_called_off_like_the_computer() {
    let mut session = Server::ours().session();
    let goes_off = |device| json!({"device": device, "filename": "benchy.gcode"});

    print(&mut session, "printing");
    hear(
        &mut session,
        "notify_tiller_power_waiting_changed",
        &json!([{"waiting": null, "devices": [goes_off("psu"), goes_off("lamp")]}]),
    );

    assert_eq!(
        afterwards(&session).as_deref(),
        Some("psu and lamp go off after this print")
    );
    assert_eq!(session.offer(&Action::CallOffPower), Offer::Ready);

    hear(
        &mut session,
        "notify_tiller_power_waiting_changed",
        &json!([{
            "waiting": {"change": "shutdown", "filename": "benchy.gcode"},
            "devices": [goes_off("psu")]
        }]),
    );

    assert_eq!(
        afterwards(&session).as_deref(),
        Some("psu goes off after this print. The computer switches off after this print")
    );
}

#[test]
fn a_stock_moonraker_is_not_asked_what_it_cannot_know() {
    let mut session = Session::new(SessionOptions::new("test", "1", ClientKind::Other));

    session.opened(NOW);

    let asked = Server::stock_moonraker().converse(&mut session);

    assert_eq!(session.phase(), Phase::Live);
    assert!(!asked.iter().any(|method| method.starts_with("tiller.")));
}
