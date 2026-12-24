mod extent;
mod klipper;
mod signing_in;
mod users;

use serde_json::json;
use tiller_protocol::calls::server::ClientKind;

use self::klipper::Klipper;
use super::*;
use crate::{Axis, Credential, Homing, Reason, ShownJob, Tone};

const START: Duration = Duration::from_secs(1_700_000_000);

struct Server {
    klippy: &'static str,
    lacks: Vec<&'static str>,
    refuses: Vec<&'static str>,
    asked: Vec<String>,
}

impl Server {
    fn new() -> Self {
        Self {
            klippy: "ready",
            lacks: Vec::new(),
            refuses: Vec::new(),
            asked: Vec::new(),
        }
    }

    fn converse(&mut self, session: &mut Session, now: Duration) {
        while let Some(frame) = session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let method = request.method.as_str();

            let answer = if self.lacks.contains(&method) {
                json!({"error": {"code": -32601, "message": "Method not found"}})
            } else if self.refuses.contains(&method) {
                json!({"error": {"code": 401, "message": "Unauthorized"}})
            } else {
                json!({"result": self.result(method)})
            };
            let mut answer = answer;

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = serde_json::to_value(&request.id).unwrap();

            self.asked.push(method.to_owned());
            session.received(now, &answer.to_string()).unwrap();
        }
    }

    fn result(&self, method: &str) -> Value {
        match method {
            "server.connection.identify" => json!({"connection_id": 1}),
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": self.klippy,
                "moonraker_version": "v0.9.3"
            }),
            "printer.info" => json!({
                "state": self.klippy,
                "state_message": format!("Klipper says {}", self.klippy),
                "hostname": "shed"
            }),
            "printer.objects.list" => json!({"objects": ["toolhead", "extruder"]}),
            "printer.objects.subscribe" => json!({
                "eventtime": 1.0,
                "status": {
                    "toolhead": {"homed_axes": "", "extruder": "extruder"},
                    "extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0}
                }
            }),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        }
    }
}

fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn session() -> Session {
    Session::new(SessionOptions::new(
        "tiller-test",
        "0.1.0",
        ClientKind::Other,
    ))
}

fn live_session() -> Session {
    let mut session = session();

    session.opened(START);
    Server::new().converse(&mut session, START);
    session.take_changes();

    assert_eq!(session.phase(), Phase::Live);

    session
}

fn session_with(klipper: &Klipper) -> Session {
    let mut session = live_session();

    klipper.report(&mut session, START);
    session.take_changes();

    session
}

fn jog(millimetres: f64) -> Action {
    Action::Jog {
        axis: Axis::X,
        millimetres,
        speed: 50.0,
    }
}

fn method(frame: &str) -> String {
    serde_json::from_str::<Request>(frame).unwrap().method
}

fn notify(session: &mut Session, now: Duration, method: &str) {
    let frame = json!({"jsonrpc": "2.0", "method": method}).to_string();

    session.received(now, &frame).unwrap();
}

#[test]
fn a_command_waiting_when_the_link_drops_is_never_sent_later() {
    let mut session = live_session();

    let homing = session
        .press(START, &Action::Home(Homing::All), None)
        .unwrap();

    session.closed();

    let outcome = homing.outcome().unwrap();
    let changes = session.take_changes();

    assert!(matches!(outcome, Err(CallError::Lost)));
    assert_eq!(changes.answers[0].call, homing.id());
    assert!(changes.is_about(Topic::Phase));

    let mut server = Server::new();

    session.opened(START + seconds(5));
    server.converse(&mut session, START + seconds(5));

    assert_eq!(session.phase(), Phase::Live);
    assert!(!server.asked.iter().any(|asked| asked == RunGcode::METHOD));
}

#[test]
fn an_answer_that_comes_after_a_reconnect_settles_nothing() {
    let mut session = live_session();

    let homing = session
        .press(START, &Action::Home(Homing::All), None)
        .unwrap();
    let frame: Request = serde_json::from_str(&session.next_frame().unwrap()).unwrap();
    let late = json!({"jsonrpc": "2.0", "result": "ok", "id": frame.id}).to_string();

    session.closed();
    session.opened(START);
    session.received(START, &late).unwrap();

    assert!(matches!(homing.outcome(), Some(Err(CallError::Lost))));
}

#[test]
fn nothing_is_sent_while_offline() {
    let mut session = session();

    let called = session.call(&GetPrinterInfo {});
    let pressed = session.press(START, &Action::EmergencyStop, None);

    assert!(matches!(called, Err(SessionError::NotConnected)));
    assert!(matches!(
        pressed,
        Err(SessionError::NotOffered(Reason::NotConnected))
    ));
    assert_eq!(session.next_frame(), None);
}

#[test]
fn the_stop_goes_ahead_of_everything_queued() {
    let mut session = live_session();

    session
        .press(START, &Action::Home(Homing::All), None)
        .unwrap();
    session.send_typed(START, "G4 P1000").unwrap();
    session.press(START, &Action::EmergencyStop, None).unwrap();
    session.press(START, &Action::EmergencyStop, None).unwrap();
    session.call(&EmergencyStop {}).unwrap();

    let sent: Vec<_> = std::iter::from_fn(|| session.next_frame())
        .map(|frame| method(&frame))
        .collect();

    assert_eq!(
        sent,
        [
            EmergencyStop::METHOD,
            EmergencyStop::METHOD,
            EmergencyStop::METHOD,
            RunGcode::METHOD,
            RunGcode::METHOD,
        ]
    );
}

#[test]
fn the_stop_does_not_wait_for_the_printer_to_be_read() {
    let mut session = session();

    session.opened(START);
    session.emergency_stop().unwrap();

    assert_eq!(
        method(&session.next_frame().unwrap()),
        EmergencyStop::METHOD
    );
}

#[test]
fn a_typed_m112_stops_at_once_and_other_text_goes_as_it_was_written() {
    let mut session = live_session();

    for (typed, sent) in [
        ("m112 ; now", EmergencyStop::METHOD),
        ("G28\nM112", EmergencyStop::METHOD),
        ("M117 M112", RunGcode::METHOD),
        ("; M112", RunGcode::METHOD),
    ] {
        session.send_typed(START, typed).unwrap();

        assert_eq!(method(&session.next_frame().unwrap()), sent, "{typed:?}");
        assert_eq!(session.console().entries().next_back().unwrap().text, typed);
    }
}

#[test]
fn a_restart_of_klipper_reads_the_printer_again_and_forgets_the_old_one() {
    let mut session = live_session();
    let mut server = Server::new();

    notify(&mut session, START, "notify_klippy_disconnected");

    assert_eq!(session.phase(), Phase::Waiting);
    assert_eq!(session.printer().klippy().state, KlippyState::Disconnected);
    assert_eq!(session.printer().heaters(), []);
    assert!(session.take_changes().touches(objects::EXTRUDER));

    server.klippy = "startup";
    session.tick(START + POLL);
    server.converse(&mut session, START + POLL);

    assert_eq!(server.asked, ["server.info", "printer.info"]);
    assert_eq!(session.printer().klippy().message, "Klipper says startup");

    server.klippy = "ready";
    notify(&mut session, START + POLL, "notify_klippy_ready");
    server.converse(&mut session, START + POLL);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.printer().heaters().len(), 1);
}

#[test]
fn klipper_in_error_is_asked_every_two_seconds_and_no_more_often() {
    let mut session = session();
    let mut server = Server::new();

    server.klippy = "error";
    session.opened(START);
    server.converse(&mut session, START);
    server.asked.clear();

    assert_eq!(session.phase(), Phase::Waiting);
    assert_eq!(session.next_tick(), Some(START + POLL));

    session.tick(START + seconds(1));

    assert_eq!(session.next_frame(), None);

    session.tick(START + seconds(2));
    server.converse(&mut session, START + seconds(2));

    assert_eq!(server.asked, ["server.info", "printer.info"]);
    assert_eq!(session.next_tick(), Some(START + seconds(4)));
}

#[test]
fn a_printer_that_was_stopped_before_we_came_is_read_all_the_same() {
    let mut session = session();
    let mut server = Server::new();

    server.klippy = "shutdown";
    session.opened(START);
    server.converse(&mut session, START);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.printer().klippy().message, "Klipper says shutdown");
    assert_eq!(session.printer().heaters().len(), 1);
    assert_eq!(
        session.offer(&Action::Home(Homing::All)),
        Offer::Refused(Reason::KlipperShutDown)
    );
}

#[test]
fn a_server_without_the_optional_methods_still_shows_its_printer() {
    let methods = [
        "server.connection.identify",
        "server.info",
        "printer.info",
        "printer.objects.list",
        "server.temperature_store",
        "server.gcode_store",
        "server.files.metadata",
    ];

    for lacking in methods
        .map(|method| vec![method])
        .into_iter()
        .chain([methods.to_vec()])
    {
        let mut session = session();
        let mut server = Server::new();

        server.lacks.clone_from(&lacking);
        session.opened(START);
        server.converse(&mut session, START);
        session.tick(START + seconds(1));

        let readings = session.temperatures().readings(objects::EXTRUDER).unwrap();

        assert_eq!(session.phase(), Phase::Live, "{lacking:?}");
        assert_eq!(session.printer().klippy().state, KlippyState::Ready);
        assert_eq!(readings.len(), 2);
        assert!(session.offer(&Action::Home(Homing::All)).is_offered());
    }
}

#[test]
fn a_server_that_refuses_us_says_why_and_is_asked_again() {
    let mut session = session();
    let mut server = Server::new();

    server.refuses = vec!["server.connection.identify", "server.info"];
    session.opened(START);
    server.converse(&mut session, START);

    assert_eq!(session.phase(), Phase::Refused);
    assert_eq!(session.refusal().unwrap().message, "Unauthorized");

    server.refuses.clear();
    session.tick(START + POLL);
    server.converse(&mut session, START + POLL);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.refusal(), None);
}

#[test]
fn a_step_nobody_answers_is_begun_again() {
    let mut session = session();
    let mut server = Server::new();

    session.opened(START);
    session.next_frame();
    session.tick(START + LONGEST_STEP);
    server.converse(&mut session, START + LONGEST_STEP);

    assert_eq!(session.phase(), Phase::Live);
}

#[test]
fn a_clock_set_back_does_not_stop_the_asking() {
    let mut session = session();
    let mut server = Server::new();

    server.klippy = "startup";
    session.opened(START);
    server.converse(&mut session, START);
    session.tick(seconds(10));

    assert_eq!(method(&session.next_frame().unwrap()), "server.info");
}

#[test]
fn a_caller_gets_the_reply_typed_or_the_reason_there_is_none() {
    let mut session = live_session();
    let mut server = Server::new();

    let info = session.call(&GetPrinterInfo {}).unwrap();
    let list = session.call(&ListObjects {}).unwrap();

    assert!(info.is_waiting());

    server.lacks = vec!["printer.objects.list"];
    server.converse(&mut session, START);

    let changes = session.take_changes();
    let info = info.outcome().unwrap().as_ref().unwrap();
    let problem = list.outcome().unwrap().as_ref().unwrap_err();

    assert_eq!(info.state, KlippyState::Ready);
    assert_eq!(problem.to_string(), "Method not found");
    assert_eq!(changes.answers.len(), 2);
    assert_eq!(changes.answers[1].call, list.id());
    assert_eq!(changes.answers[1].method, ListObjects::METHOD);
}

#[test]
fn an_answer_nobody_holds_a_ticket_for_is_still_told() {
    let mut session = live_session();

    drop(session.call(&GetPrinterInfo {}).unwrap());
    Server::new().converse(&mut session, START);

    assert_eq!(session.take_changes().answers.len(), 1);
}

#[test]
fn a_reply_in_another_shape_is_a_problem_of_its_own() {
    let mut session = live_session();

    let ticket = session.call(&ListObjects {}).unwrap();
    let frame: Request = serde_json::from_str(&session.next_frame().unwrap()).unwrap();
    let odd = json!({"jsonrpc": "2.0", "result": [1, 2], "id": frame.id}).to_string();

    session.received(START, &odd).unwrap();

    assert!(matches!(
        ticket.outcome(),
        Some(Err(CallError::Unexpected {
            method: "printer.objects.list",
            ..
        }))
    ));
}

#[test]
fn a_frame_that_cannot_be_read_changes_nothing() {
    let mut session = live_session();

    let refused = session.received(START, "{not json");

    assert!(matches!(refused, Err(SessionError::Unreadable(_))));
    assert_eq!(session.phase(), Phase::Live);
    assert!(session.take_changes().is_empty());
}

#[test]
fn what_is_not_offered_is_not_sent() {
    let mut session = live_session();

    let jogged = session.press(START, &jog(10.0), None);

    assert!(matches!(
        jogged,
        Err(SessionError::NotOffered(Reason::NotHomed(Axis::X)))
    ));
    assert_eq!(session.next_frame(), None);
}

fn prints(session: &mut Session, file: &str, state: &str) {
    let frame = json!({
        "jsonrpc": "2.0",
        "method": "notify_status_update",
        "params": [
            {
                "print_stats": {"filename": file, "state": state},
                "pause_resume": {"is_paused": state == "paused"},
                "virtual_sdcard": {"progress": 0.5}
            },
            2.0
        ]
    });

    session.received(START, &frame.to_string()).unwrap();
    Server::new().converse(session, START);
}

#[test]
fn a_yes_to_one_question_is_not_taken_for_another() {
    let mut session = live_session();

    prints(&mut session, "benchy.gcode", "printing");

    let agreed_to = session.offer(&Action::Cancel).question().cloned().unwrap();

    prints(&mut session, "bracket.gcode", "printing");

    let Err(SessionError::NotAgreedTo(asked_now)) =
        session.press(START, &Action::Cancel, Some(&agreed_to))
    else {
        panic!("the print agreed to is not the one that is on");
    };

    assert_eq!(agreed_to.title, "Cancel benchy.gcode?");
    assert_eq!(asked_now.title, "Cancel bracket.gcode?");
    assert_eq!(session.next_frame(), None);

    session
        .press(START, &Action::Cancel, Some(&asked_now))
        .unwrap();

    assert_eq!(
        method(&session.next_frame().unwrap()),
        "printer.print.cancel"
    );
}

#[test]
fn what_nobody_agreed_to_is_not_sent() {
    let mut session = live_session();

    prints(&mut session, "benchy.gcode", "standby");

    for action in [
        Action::Start {
            file: "benchy.gcode".to_owned(),
        },
        Action::DeletePrint {
            id: "000001".to_owned(),
            name: "benchy.gcode".to_owned(),
        },
        Action::RestartKlipper,
        Action::RestartFirmware,
    ] {
        let question = session.offer(&action).question().cloned();
        let refusal = session.press(START, &action, None).unwrap_err();

        assert!(
            matches!(&refusal, SessionError::NotAgreedTo(asked) if Some(asked) == question.as_ref()),
            "{action:?}: {refusal:?}"
        );
        assert_eq!(session.next_frame(), None);
    }
}

#[test]
fn a_yes_does_not_carry_out_what_is_no_longer_offered() {
    let mut session = live_session();

    prints(&mut session, "benchy.gcode", "printing");

    let agreed_to = session.offer(&Action::Cancel).question().cloned().unwrap();

    prints(&mut session, "benchy.gcode", "complete");

    let refusal = session.press(START, &Action::Cancel, Some(&agreed_to));

    assert!(matches!(
        refusal,
        Err(SessionError::NotOffered(Reason::NothingPrinting))
    ));
    assert_eq!(session.next_frame(), None);
}

#[test]
fn stopping_pausing_and_resuming_need_no_agreement() {
    let mut session = live_session();

    for (state, action, expected) in [
        ("printing", Action::Pause, "printer.print.pause"),
        ("paused", Action::Resume, "printer.print.resume"),
        ("printing", Action::EmergencyStop, "printer.emergency_stop"),
    ] {
        prints(&mut session, "benchy.gcode", state);
        session.press(START, &action, None).unwrap();

        assert_eq!(method(&session.next_frame().unwrap()), expected);
    }
}

#[test]
fn a_jog_klipper_refuses_leaves_the_printer_as_it_was() {
    for is_absolute in [true, false] {
        let mut klipper = Klipper::at(100.0);

        klipper.modes.is_absolute = is_absolute;

        let before = klipper.modes;
        let mut session = session_with(&klipper);

        let ticket = session.press(START, &jog(50.0), None).unwrap();

        klipper.answer_all(&mut session, START);

        let told = session.take_changes().answers;
        let reported = session.printer().gcode_move();

        assert_eq!(
            ticket.outcome().unwrap().as_ref().unwrap_err().to_string(),
            "Move out of range"
        );
        assert_eq!(reported.absolute_coordinates, is_absolute);
        assert_eq!(klipper.modes, before);
        assert_eq!(klipper.position, Klipper::at(100.0).position);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].call, ticket.id());
    }
}

#[test]
fn a_refused_extrusion_leaves_the_extruder_in_the_mode_it_was_in() {
    let mut klipper = Klipper::at(100.0);

    let before = klipper.modes;
    let mut session = session_with(&klipper);

    klipper.is_cold = true;

    let ticket = session
        .press(
            START,
            &Action::Extrude {
                millimetres: 5.0,
                speed: 5.0,
            },
            None,
        )
        .unwrap();

    klipper.answer_all(&mut session, START);

    assert!(ticket.outcome().unwrap().is_err());
    assert_eq!(klipper.modes, before);
}

#[test]
fn what_is_typed_right_after_a_refused_jog_goes_where_it_says() {
    let mut klipper = Klipper::at(100.0);

    let mut session = session_with(&klipper);

    session.press(START, &jog(50.0), None).unwrap();
    session.send_typed(START, "G1 X5").unwrap();
    klipper.answer_all(&mut session, START);

    assert_eq!(klipper.position, Klipper::at(5.0).position);
}

#[test]
fn two_quick_jogs_add_up() {
    let mut klipper = Klipper::at(100.0);

    let before = klipper.modes;
    let mut session = session_with(&klipper);

    session.press(START, &jog(10.0), None).unwrap();
    session.press(START, &jog(10.0), None).unwrap();
    klipper.answer_all(&mut session, START);

    assert_eq!(klipper.position, Klipper::at(120.0).position);
    assert_eq!(klipper.modes, before);
}

#[test]
fn quick_jogs_that_are_refused_neither_change_the_mode_nor_the_next_one() {
    let mut klipper = Klipper::at(100.0);

    let before = klipper.modes;
    let mut session = session_with(&klipper);

    for millimetres in [50.0, 50.0, 10.0, 50.0] {
        session.press(START, &jog(millimetres), None).unwrap();
    }

    klipper.answer_all(&mut session, START);

    assert_eq!(klipper.position, Klipper::at(110.0).position);
    assert_eq!(klipper.modes, before);
}

#[test]
fn a_jog_cut_off_from_its_restore_is_not_finished_after_a_reconnect() {
    let mut klipper = Klipper::at(100.0);

    let mut session = session_with(&klipper);

    session.press(START, &jog(50.0), None).unwrap();

    let jogged = session.next_frame().unwrap();

    klipper.answer(&mut session, START, &jogged);
    session.closed();
    session.opened(START);

    let first = session.next_frame().unwrap();

    assert_eq!(method(&first), "server.connection.identify");
    assert_eq!(session.next_frame(), None);
}

#[test]
fn temperatures_are_sampled_every_second_whoever_wakes_the_session() {
    let mut session = live_session();

    session
        .received(
            START + seconds(3),
            &json!({
                "jsonrpc": "2.0",
                "method": "notify_status_update",
                "params": [{"extruder": {"temperature": 30.0}}, 4.0]
            })
            .to_string(),
        )
        .unwrap();
    session.tick(START + seconds(4));

    let temperatures: Vec<_> = session
        .temperatures()
        .readings(objects::EXTRUDER)
        .unwrap()
        .filter_map(|reading| reading.temperature)
        .collect();

    assert_eq!(temperatures, [20.0, 20.0, 20.0, 20.0, 30.0]);
    assert_eq!(session.next_tick(), Some(START + seconds(5)));
}

#[test]
fn a_file_printed_a_second_time_is_looked_up_again() {
    let mut session = live_session();
    let mut server = Server::new();

    for state in ["printing", "complete", "printing", "paused", "printing"] {
        let update = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [{"print_stats": {"filename": "a.gcode", "state": state}}, 1.0]
        });

        session.received(START, &update.to_string()).unwrap();
        server.converse(&mut session, START);
    }

    assert_eq!(
        server.asked,
        ["server.files.metadata", "server.files.metadata"]
    );
}

#[test]
fn what_was_known_outlives_the_connection_and_every_failed_attempt() {
    let mut session = live_session();
    let lost_at = START + seconds(5);

    session.tick(lost_at);
    session.closed();
    session.opened(lost_at + seconds(60));
    session.closed();

    let known = session.known();

    assert_eq!(known.old_since, Some(lost_at));
    assert_eq!(known.printer.heaters().len(), 1);
    assert_eq!(session.hostname(), Some("shed"));
    assert_eq!(session.printer().heaters(), []);
    assert_eq!(
        session.offer(&Action::Home(Homing::All)),
        Offer::Refused(Reason::NotConnected)
    );

    session.take_changes();
    session.opened(lost_at + seconds(90));
    Server::new().converse(&mut session, lost_at + seconds(90));

    assert_eq!(session.known().old_since, None);
    assert!(session.take_changes().touches("extruder"));
}

#[test]
fn a_new_session_shows_what_the_one_before_it_remembered_until_it_has_read_the_printer() {
    let mut before = live_session();

    before.closed();

    let mut session = Session::new(SessionOptions {
        remembered: before.remember(),
        ..SessionOptions::new("test", "1", ClientKind::Mobile)
    });

    assert_eq!(session.known().old_since, Some(START));
    assert!(session.known().printer.heater("extruder").is_some());
    assert_eq!(session.printer().heaters(), []);

    session.opened(START + seconds(60));

    assert_eq!(session.known().old_since, Some(START));

    Server::new().converse(&mut session, START + seconds(61));

    assert_eq!(session.known().old_since, None);
}

#[test]
fn a_session_that_never_met_a_printer_remembers_none() {
    assert!(session().remember().is_none());
}

#[test]
fn a_klipper_in_error_does_not_replace_what_was_known() {
    let lost_at = START + seconds(5);
    let says_so = json!({
        "jsonrpc": "2.0",
        "method": "notify_status_update",
        "params": [
            {
                "webhooks": {"state": "error", "state_message": "mcu is shut down"},
                "configfile": {"warnings": []}
            },
            1.0
        ]
    })
    .to_string();
    let mut read_before = live_session();
    let mut never_read = session();

    read_before.tick(lost_at);
    read_before.closed();

    for session in [&mut read_before, &mut never_read] {
        session.opened(lost_at + seconds(2));
        session.received(lost_at + seconds(2), &says_so).unwrap();
        session.closed();
    }

    let known = read_before.known();

    assert_eq!(known.old_since, Some(lost_at));
    assert_eq!(known.printer.heaters().len(), 1);
    assert_eq!(never_read.known().old_since, None);
}

#[test]
fn a_printer_that_was_never_read_leaves_nothing_old_behind() {
    let mut session = session();

    session.opened(START);
    session.closed();

    assert_eq!(session.known().old_since, None);
    assert_eq!(session.hostname(), None);
}

#[test]
fn the_restart_klipper_asks_for_is_offered_first() {
    let ask_for = |command: &str| {
        let mut session = live_session();
        let update = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [
                {"webhooks": {"state": "error", "state_message": format!("use {command:?}")}},
                1.0
            ]
        });

        session.received(START, &update.to_string()).unwrap();
        session.summary().remedies[0].clone()
    };

    assert_eq!(ask_for("RESTART"), Action::RestartKlipper);
    assert_eq!(ask_for("FIRMWARE_RESTART"), Action::RestartFirmware);
}

#[test]
fn no_credential_is_ever_printed() {
    let mut options = SessionOptions::new("tiller-test", "0.1.0", ClientKind::Web);

    options.credential = Some(Credential::ApiKey("hunter2".to_owned()));

    let shown = format!("{options:?}");
    let mut session = Session::new(options);

    session.opened(START);

    assert!(!shown.contains("hunter2"));
    assert!(!format!("{session:?}").contains("hunter2"));
    assert!(session.next_frame().unwrap().contains("hunter2"));
}

fn print_report(state: &str, elapsed: f64) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "notify_status_update",
        "params": [{
            "print_stats": {
                "state": state,
                "filename": "parts/benchy.gcode",
                "print_duration": elapsed
            },
            "virtual_sdcard": {"progress": 0.25, "is_active": state == "printing"}
        }, 1.0]
    })
    .to_string()
}

#[test]
fn a_header_shows_a_job_while_there_is_one_and_what_is_left_only_while_it_is_under_way() {
    let mut session = live_session();

    assert_eq!(ShownJob::of(&session), None);

    let printing = ShownJob {
        name: "benchy.gcode".to_owned(),
        progress: 0.25,
        share: "25.0 %".to_owned(),
        left: Some("5 min 00 s".to_owned()),
        tone: Tone::Good,
    };

    session
        .received(START, &print_report("printing", 100.0))
        .unwrap();

    assert_eq!(ShownJob::of(&session), Some(printing.clone()));

    session
        .received(START, &print_report("paused", 100.0))
        .unwrap();

    assert_eq!(
        ShownJob::of(&session),
        Some(ShownJob {
            tone: Tone::Warning,
            ..printing.clone()
        })
    );

    session.closed();

    assert_eq!(
        ShownJob::of(&session),
        Some(ShownJob {
            left: None,
            tone: Tone::Quiet,
            ..printing
        })
    );

    session.opened(START);
    Server::new().converse(&mut session, START);
    session
        .received(START, &print_report("complete", 400.0))
        .unwrap();

    assert_eq!(ShownJob::of(&session), None);
}

#[test]
fn a_time_left_nobody_knows_yet_is_a_dash_that_keeps_its_room() {
    let mut session = live_session();

    session
        .received(START, &print_report("printing", 0.0))
        .unwrap();

    let job = ShownJob::of(&session).unwrap();

    assert_eq!(job.left.as_deref(), Some("–"));
}

#[test]
fn overview_follows_each_print_and_drops_stale_readings_and_jobs() {
    use crate::OverviewRow;

    let mut printing = live_session();
    let mut idle = live_session();
    let mut locked = session();
    let mut server = Server::new();

    server.refuses.push("server.info");
    locked.opened(START);
    server.converse(&mut locked, START);

    let read = |session: &Session| OverviewRow::of(session, START, |_| 0);
    let report = |session: &mut Session, status: Value| {
        let frame =
            json!({"jsonrpc": "2.0", "method":"notify_status_update","params":[status,2.0]});

        session.received(START, &frame.to_string()).unwrap();
    };

    report(
        &mut printing,
        json!({
            "print_stats":{"state":"printing","filename":"folder/boat.gcode","print_duration":60.0},
            "virtual_sdcard":{"progress":0.5}
        }),
    );

    let row = read(&printing);
    let job = row.job.unwrap();

    assert_eq!(row.state, "Printing");
    assert_eq!(job.name, "boat.gcode");
    assert_eq!(job.left, Some(crate::format::duration(seconds(60))));
    assert_eq!(row.temperatures.len(), 1);
    assert_eq!(read(&idle).state, "Ready");
    assert_eq!(read(&locked).words, OverviewRow::SIGN_IN);

    report(&mut printing, json!({"pause_resume":{"is_paused":true}}));
    report(
        &mut idle,
        json!({"webhooks":{"state":"shutdown","state_message":"Heater fault"}}),
    );

    assert_eq!(read(&printing).state, "Paused");
    assert_eq!(read(&idle).words, "Heater fault");

    printing.closed();

    let gone = read(&printing);

    assert!(gone.words.contains("No connection since"));
    assert_eq!(gone.temperatures, [] as [(String, String); 0]);
    assert!(gone.job.is_none());
    assert!(gone.stop_refused.is_some());
}

#[test]
fn overview_only_subscribes_to_the_fields_drawn_and_reads_nothing_else() {
    let mut watching = session();
    let mut server = Server::new();

    watching.options.overview_only = true;
    watching.opened(START);
    server.converse(&mut watching, START);

    assert_eq!(
        server.asked,
        [
            "server.connection.identify",
            "server.info",
            "printer.info",
            "printer.objects.list",
            "printer.objects.subscribe"
        ]
    );
    assert_eq!(watching.next_tick(), None);

    let frame = json!({"jsonrpc":"2.0","method":"notify_status_update","params":[{"print_stats":{"filename":"a.gcode","state":"printing"}},1.0]});

    watching.received(START, &frame.to_string()).unwrap();
    watching.subscribe(
        [
            "toolhead",
            "extruder",
            "gcode_macro HELLO",
            "print_stats",
            "filament_switch_sensor runout",
        ]
        .map(str::to_owned)
        .into(),
    );

    let sent: Value = serde_json::from_str(&watching.next_frame().unwrap()).unwrap();

    assert_eq!(
        sent["params"]["objects"],
        json!({
            "extruder":["temperature","target"],
            "filament_switch_sensor runout":["enabled","filament_detected"],
            "print_stats":["state","message","filename","print_duration","total_duration"]
        })
    );
    assert!(!watching.has_unsent());
}
