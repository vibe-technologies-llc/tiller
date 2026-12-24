use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, Phase, Question, QueueWork, Session, SessionError, SessionOptions, Topic,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_secs(1_700_000_000);
const FILE: &str = "plates/bracket.gcode";
const CHECK: &str = "tiller.files.check";
const START: &str = "printer.print.start";
const ALWAYS_SAID: &str = "The printer starts right away. The bed has to be clear.";

fn session(components: &[&str]) -> Session {
    let mut session = Session::new(SessionOptions::new("test", "1", ClientKind::Other));

    session.opened(NOW);

    while let Some(request) = next(&mut session) {
        let result = match request.method.as_str() {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "virtual_sdcard"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"filename": "", "state": "standby"},
                "virtual_sdcard": {"progress": 0.0}
            }}),
            _ => json!("ok"),
        };

        answer(&mut session, &request, &result);
    }

    assert_eq!(session.phase(), Phase::Live);

    session.take_changes();
    session
}

fn beside_tillerd() -> Session {
    session(&["history", "tiller"])
}

fn next(session: &mut Session) -> Option<Request> {
    Some(serde_json::from_str(&session.next_frame()?).unwrap())
}

fn answer(session: &mut Session, request: &Request, result: &Value) {
    let frame = json!({"jsonrpc": "2.0", "id": request.id, "result": result});

    session.received(NOW, &frame.to_string()).unwrap();
}

fn refuse(session: &mut Session, request: &Request, code: i64, message: &str) {
    let error = json!({"code": code, "message": message});
    let frame = json!({"jsonrpc": "2.0", "id": request.id, "error": error});

    session.received(NOW, &frame.to_string()).unwrap();
}

fn hear(session: &mut Session, method: &str, params: &Value) {
    let frame = json!({"jsonrpc": "2.0", "method": method, "params": params});

    session.received(NOW, &frame.to_string()).unwrap();
}

fn start() -> Action {
    Action::Start {
        file: FILE.to_owned(),
    }
}

fn asks(session: &mut Session, agreed_to: Option<&Question>) -> Question {
    match session.press(NOW, &start(), agreed_to) {
        Err(SessionError::NotAgreedTo(question)) => question,
        other => panic!("a question was expected, not {other:?}"),
    }
}

fn asked_now(session: &Session) -> Question {
    session.offer(&start()).question().cloned().unwrap()
}

fn said_of_the_check(question: &Question) -> &str {
    question
        .consequence
        .strip_prefix(ALWAYS_SAID)
        .unwrap()
        .trim_start_matches('\n')
}

fn standing(standing: &str) -> Value {
    json!({"filename": FILE, "standing": standing, "report": null, "reason": null})
}

fn finding(severity: &str, certainty: &str, title: &str, line: u64) -> Value {
    json!({
        "check": "reach",
        "severity": severity,
        "certainty": certainty,
        "title": title,
        "explanation": "",
        "place": {"line": line, "line_starts_at": 0, "from": 0, "to": 2},
        "count": 1
    })
}

fn checked(findings: &[Value]) -> Value {
    json!({
        "filename": FILE,
        "standing": "checked",
        "report": {
            "findings": findings,
            "left_out": 0,
            "lines": 120,
            "bytes": 4000,
            "lines_too_long": 0,
            "is_complete": true,
            "knows_the_printer": true,
            "looked_at": [],
            "not_followed": [],
            "summary": "Nothing was found. Klipper has the last word on what the printer does."
        },
        "reason": null
    })
}

fn told(said: &Value) -> (Session, Question) {
    let mut session = beside_tillerd();

    asks(&mut session, None);

    let request = next(&mut session).unwrap();

    answer(&mut session, &request, said);

    let question = asked_now(&session);

    (session, question)
}

#[test]
fn the_question_before_a_print_names_what_was_found_worst_first_and_the_print_starts_all_the_same()
{
    let (mut session, question) = told(&checked(&[
        finding("worth_a_look", "certain", "Nothing turns the bed off", 3),
        finding("can_harm", "possible", "The nozzle runs into the print", 90),
        finding("ends_the_print", "possible", "M900 is not known", 5),
        finding("ends_the_print", "certain", "X 300 mm is out of reach", 40),
        finding("worth_a_look", "possible", "A move without speed", 7),
    ]));

    assert_eq!(
        said_of_the_check(&question),
        "The check of the file found:\n\
         – Ends the print: X 300 mm is out of reach (line\u{a0}40)\n\
         – May end the print: M900 is not known (line\u{a0}5)\n\
         – May do harm: The nozzle runs into the print (line\u{a0}90)\n\
         and 2 more"
    );
    assert!(!question.is_provisional);

    session.press(NOW, &start(), Some(&question)).unwrap();

    assert_eq!(next(&mut session).unwrap().method, START);
}

#[test]
fn a_file_with_nothing_found_or_never_checked_says_so_and_is_not_called_safe() {
    let standings = [
        (checked(&[]), "The file was checked. Nothing was found."),
        (standing("running"), "The file is being checked right now."),
        (standing("in_line"), "The file has not been checked yet."),
        (
            standing("after_the_print"),
            "The file has not been checked.",
        ),
        (
            standing("without_klipper"),
            "The file has not been checked, since Klipper",
        ),
        (
            json!({"filename": FILE, "standing": "failed", "reason": "it takes more than 9 s"}),
            "The file could not be checked: it takes more than 9 s",
        ),
        (
            standing("put_off"),
            "Whether the file was checked is not known.",
        ),
        (json!(7), "Whether the file was checked is not known: "),
    ];

    for (said, words) in standings {
        let (_, question) = told(&said);
        let shown = said_of_the_check(&question);

        assert!(shown.starts_with(words), "{shown}");
        assert!(!shown.to_lowercase().contains("safe"), "{shown}");
        assert!(!question.is_provisional);
    }
}

#[test]
fn a_yes_from_before_the_answer_is_enough_only_while_there_is_none() {
    let mut session = beside_tillerd();

    let early = asks(&mut session, None);
    let request = next(&mut session).unwrap();

    assert_eq!(request.method, CHECK);
    assert!(early.is_provisional);
    assert!(session.take_changes().is_about(Topic::Checks));

    answer(
        &mut session,
        &request,
        &checked(&[finding("ends_the_print", "certain", "Too far", 2)]),
    );

    let anew = asks(&mut session, Some(&early));

    assert!(session.take_changes().is_about(Topic::Checks));
    assert!(anew.consequence.contains("Too far"));

    session.press(NOW, &start(), Some(&anew)).unwrap();

    let mut unanswered = beside_tillerd();

    let question = asks(&mut unanswered, None);

    unanswered.press(NOW, &start(), Some(&question)).unwrap();

    assert_eq!(next(&mut unanswered).unwrap().method, CHECK);
    assert_eq!(next(&mut unanswered).unwrap().method, START);
}

#[test]
fn a_check_that_ends_and_a_file_that_changes_are_looked_up_anew() {
    let (mut session, before) = told(&standing("in_line"));

    hear(
        &mut session,
        "notify_tiller_file_checked",
        &json!([{"filename": "another.gcode", "standing": "checked"}]),
    );

    assert_eq!(next(&mut session).map(|request| request.method), None);

    hear(
        &mut session,
        "notify_tiller_file_checked",
        &json!([{"filename": FILE, "standing": "checked"}]),
    );

    let request = next(&mut session).unwrap();

    answer(&mut session, &request, &checked(&[]));

    let after = asked_now(&session);

    hear(
        &mut session,
        "notify_filelist_changed",
        &json!([{"action": "modify_file", "item": {
            "root": "gcodes", "path": FILE, "modified": 1.0, "size": 5, "permissions": "rw"
        }}]),
    );

    assert_ne!(before, after);
    assert!(!after.is_provisional);
    assert!(asked_now(&session).is_provisional);
    assert_eq!(next(&mut session).unwrap().method, CHECK);
}

#[test]
fn nothing_is_said_of_checks_where_the_server_has_none() {
    let mut stock = session(&["history"]);
    let mut older = beside_tillerd();

    let at_stock = asks(&mut stock, None);

    asks(&mut older, None);

    let request = next(&mut older).unwrap();

    refuse(&mut older, &request, -32601, "Method not found");

    let at_an_older = asks(&mut older, None);

    assert_eq!(at_stock.consequence, ALWAYS_SAID);
    assert_eq!(at_an_older.consequence, ALWAYS_SAID);
    assert!(next(&mut stock).is_none());
    assert!(next(&mut older).is_none());
}

#[test]
fn what_was_found_is_forgotten_with_the_link() {
    let (mut session, question) = told(&checked(&[]));

    session.closed();

    let forgotten = session.printer().clone();

    assert!(question.consequence.contains("The file was checked."));
    assert_eq!(forgotten, tiller_client::Printer::default());
}

#[test]
fn starting_the_queue_says_what_was_found_in_its_first_file() {
    let mut session = session(&["history", "job_queue", "tiller"]);
    let start_the_queue = Action::Queue(QueueWork::Start);

    session.read_queue();

    while let Some(request) = next(&mut session) {
        let result = match request.method.as_str() {
            "server.job_queue.status" => json!({
                "queue_state": "paused",
                "queued_jobs": [
                    {"filename": FILE, "job_id": "1", "time_added": 0.0, "time_in_queue": 0.0},
                    {"filename": "b.gcode", "job_id": "2", "time_added": 0.0, "time_in_queue": 0.0}
                ]
            }),
            _ => json!({}),
        };

        answer(&mut session, &request, &result);
    }

    let at_first = match session.press(NOW, &start_the_queue, None) {
        Err(SessionError::NotAgreedTo(question)) => question,
        other => panic!("a question was expected, not {other:?}"),
    };

    let request = next(&mut session).unwrap();

    assert!(at_first.is_provisional);
    assert_eq!(request.method, CHECK);

    answer(
        &mut session,
        &request,
        &checked(&[finding(
            "ends_the_print",
            "certain",
            "X 300 mm is out of reach",
            40,
        )]),
    );

    let offer = session.offer(&start_the_queue);
    let question = offer.question().unwrap();

    assert!(!question.is_provisional);
    assert!(question.consequence.contains("X 300 mm is out of reach"));

    session
        .press(NOW, &start_the_queue, Some(question))
        .unwrap();

    assert_eq!(next(&mut session).unwrap().method, "server.job_queue.start");
}
