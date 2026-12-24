use super::*;

const WHAT_EVERYTHING_ADDS: [&str; 5] = [
    "printer.objects.list",
    "printer.objects.subscribe",
    "printer.gcode.help",
    "server.temperature_store",
    "server.gcode_store",
];

fn watching() -> (Session, Server) {
    let mut session = session();
    let mut server = Server::new();

    session.options.overview_only = true;
    session.opened(START);
    server.converse(&mut session, START);
    session.take_changes();
    server.asked.clear();

    assert_eq!(session.phase(), Phase::Live);
    assert!(!session.knows_everything());

    (session, server)
}

fn objects_subscribed_to(session: &mut Session, server: &mut Server) -> Value {
    let list = session.next_frame().unwrap();
    let id = serde_json::from_str::<Value>(&list).unwrap()["id"].clone();

    let listed = json!({"jsonrpc": "2.0", "id": id, "result": server.result(&method(&list))});

    session.received(START, &listed.to_string()).unwrap();

    let frames: Vec<_> = std::iter::from_fn(|| session.next_frame()).collect();
    let subscription = frames
        .iter()
        .find(|frame| method(frame) == "printer.objects.subscribe")
        .unwrap();

    serde_json::from_str::<Value>(subscription).unwrap()["params"]["objects"].clone()
}

#[test]
fn a_session_that_watches_reads_everything_over_the_same_link_and_says_when_it_has() {
    let (mut session, mut server) = watching();

    session.read_everything();

    assert_eq!(session.phase(), Phase::Live);
    assert!(!session.has_read_everything());

    server.converse(&mut session, START);

    for asked in WHAT_EVERYTHING_ADDS {
        assert!(
            server.asked.iter().any(|known| known == asked),
            "{asked}: {:?}",
            server.asked
        );
    }

    assert!(!server.asked.iter().any(|asked| asked.contains("identify")));
    assert!(session.knows_everything() && session.has_read_everything());
    assert!(session.take_changes().is_about(Topic::Extent));

    server.asked.clear();
    session.read_everything();
    server.converse(&mut session, START);

    assert_eq!(server.asked, [""; 0]);
}

#[test]
fn a_press_under_way_outlasts_a_change_of_what_is_read() {
    let (mut session, mut server) = watching();
    let stop = session.emergency_stop().unwrap();

    let frame = session.next_frame().unwrap();
    let id = serde_json::from_str::<Value>(&frame).unwrap()["id"].clone();

    session.read_everything();
    server.converse(&mut session, START);
    session.read_the_overview_only();
    server.converse(&mut session, START);

    assert!(stop.outcome().is_none());

    let answer = json!({"jsonrpc": "2.0", "id": id, "result": "ok"});

    session.received(START, &answer.to_string()).unwrap();

    assert!(matches!(stop.outcome(), Some(Ok(_))));
}

#[test]
fn a_session_that_read_everything_goes_back_to_the_overview() {
    let (mut session, mut server) = watching();

    session.read_everything();
    server.converse(&mut session, START);
    session.read_the_overview_only();

    assert!(!session.knows_everything());

    let objects = objects_subscribed_to(&mut session, &mut server);

    assert_eq!(objects, json!({"extruder": ["temperature", "target"]}));

    server.converse(&mut session, START);

    assert_eq!(session.phase(), Phase::Live);
    assert_eq!(session.next_tick(), None);
}

#[test]
fn a_change_while_the_subscription_is_on_its_way_ends_at_what_was_asked_last() {
    let mut session = session();
    let mut server = Server::new();

    session.options.overview_only = true;
    session.opened(START);

    while let Some(frame) = session.next_frame() {
        let request = serde_json::from_str::<Value>(&frame).unwrap();
        let answer = json!({
            "jsonrpc": "2.0", "id": request["id"], "result": server.result(&method(&frame))
        });

        if method(&frame) == "printer.objects.subscribe" {
            session.read_everything();
        }

        session.received(START, &answer.to_string()).unwrap();
    }

    server.converse(&mut session, START);

    assert!(session.has_read_everything() && session.knows_everything());
}

#[test]
fn while_klipper_does_not_run_there_is_nothing_more_to_read() {
    let mut session = session();
    let mut server = Server::new();

    server.klippy = "error";
    session.options.overview_only = true;
    session.opened(START);
    server.converse(&mut session, START);
    session.read_everything();
    server.converse(&mut session, START);

    assert_eq!(session.phase(), Phase::Waiting);
    assert!(session.has_read_everything());
    assert!(!session.knows_everything());
}
