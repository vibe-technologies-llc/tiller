use tiller_protocol::calls::server::GcodeOrigin;

use super::*;

const NOON: Duration = Duration::from_hours(12);

fn shown(console: &Console) -> Vec<(ConsoleKind, &str)> {
    console
        .entries()
        .map(|entry| (entry.kind, entry.text.as_str()))
        .collect()
}

fn stored(message: &str, origin: GcodeOrigin) -> StoredGcode {
    StoredGcode {
        message: message.to_owned(),
        time: 10.0,
        origin,
    }
}

#[test]
fn what_klipper_answers_is_told_apart_by_how_it_starts() {
    let mut console = Console::new(10);

    console.command(NOON, "G28", Origin::Typed);
    console.response(NOON, "!! Must home axis first");
    console.response(NOON, "// probe at 1,2\n// is z=0.1");
    console.response(NOON, "echo: purging");
    console.response(NOON, "ok T:20.0");

    assert_eq!(
        shown(&console),
        [
            (ConsoleKind::Command, "G28"),
            (ConsoleKind::Error, "Must home axis first"),
            (ConsoleKind::Response, "probe at 1,2\nis z=0.1"),
            (ConsoleKind::Echo, "echo: purging"),
            (ConsoleKind::Response, "ok T:20.0"),
        ]
    );
}

#[test]
fn the_oldest_entries_make_room() {
    let mut console = Console::new(2);

    for command in ["G1", "G2", "G3"] {
        console.command(NOON, command, Origin::Typed);
    }

    assert_eq!(
        shown(&console),
        [(ConsoleKind::Command, "G2"), (ConsoleKind::Command, "G3")]
    );
}

#[test]
fn a_command_sent_while_the_store_was_on_its_way_stays() {
    let mut console = Console::new(10);

    console.command(NOON, "M84", Origin::Typed);
    console.store_asked();
    console.command(NOON, "G28", Origin::Typed);
    console.seed(vec![
        stored("M84", GcodeOrigin::Command),
        stored("// off", GcodeOrigin::Response),
    ]);

    let serials: Vec<_> = console.entries().map(|entry| entry.serial).collect();

    assert_eq!(
        shown(&console),
        [
            (ConsoleKind::Command, "M84"),
            (ConsoleKind::Response, "off"),
            (ConsoleKind::Command, "G28"),
        ]
    );
    assert_eq!(serials, [2, 3, 4]);
}

fn said_at(at: Duration, message: &str, origin: GcodeOrigin) -> StoredGcode {
    StoredGcode {
        time: at.as_secs_f64(),
        ..stored(message, origin)
    }
}

#[test]
fn a_store_read_again_adds_what_was_missed_and_leaves_the_rest_in_place() {
    let mut console = Console::new(10);

    console.command(NOON, "G28", Origin::Pressed);
    console.response(NOON, "// homed");

    let lost = console.command(NOON, "PROBE", Origin::Typed);

    console.went_wrong(NOON, lost, "the connection was lost");
    console.store_asked();
    console.command(NOON, "M84", Origin::Typed);
    console.seed(vec![
        said_at(NOON, "G28", GcodeOrigin::Command),
        said_at(NOON, "// homed", GcodeOrigin::Response),
        said_at(NOON, "PROBE", GcodeOrigin::Command),
        said_at(NOON, "// is z=0.1", GcodeOrigin::Response),
        said_at(NOON, "M117 hello", GcodeOrigin::Command),
    ]);

    let entries: Vec<_> = console
        .entries()
        .map(|entry| (entry.serial, entry.text.as_str(), entry.is_pressed))
        .collect();

    assert_eq!(
        entries,
        [
            (0, "G28", true),
            (1, "homed", false),
            (2, "PROBE", false),
            (3, "the connection was lost", false),
            (5, "is z=0.1", false),
            (6, "M117 hello", false),
            (7, "M84", false),
        ]
    );
}

#[test]
fn an_answer_said_twice_long_apart_is_not_taken_for_the_known_one() {
    let mut console = Console::new(10);

    console.response(NOON, "// Klipper state: Ready");
    console.store_asked();
    console.seed(vec![
        said_at(NOON, "// Klipper state: Ready", GcodeOrigin::Response),
        said_at(NOON, "// Klipper state: Shutdown", GcodeOrigin::Response),
        said_at(
            NOON + Duration::from_hours(1),
            "// Klipper state: Ready",
            GcodeOrigin::Response,
        ),
    ]);

    assert_eq!(console.entries().len(), 3);
    assert_eq!(console.oldest(), Some(0));
}

#[test]
fn a_refusal_is_shown_once_whoever_tells_of_it_first() {
    let mut console = Console::new(10);

    let first = console.command(NOON, "G1 X10", Origin::Typed);

    console.response(NOON, "!! Must home axis first");
    console.went_wrong(NOON, first, "Must home axis first\n");

    let second = console.command(NOON, "G1 X20", Origin::Typed);

    console.went_wrong(NOON, second, "Must home axis first");
    console.response(NOON, "!! Must home axis first");

    let refusals = console
        .entries()
        .filter(|entry| entry.is_an_error())
        .count();

    assert_eq!(refusals, 2);
}

#[test]
fn what_was_typed_outlives_the_list_and_what_was_pressed_is_not_among_it() {
    let mut console = Console::new(1);

    console.command(NOON, "G28", Origin::Typed);
    console.command(NOON, "G28", Origin::Typed);
    console.command(NOON, "M220 S120", Origin::Pressed);
    console.seed(vec![
        stored("BED_MESH_CLEAR", GcodeOrigin::Command),
        stored(
            "SAVE_GCODE_STATE NAME=tiller_move\nG91\nG1 X1\nRESTORE_GCODE_STATE \
             NAME=tiller_move",
            GcodeOrigin::Command,
        ),
        stored("RESTORE_GCODE_STATE NAME=tiller_move", GcodeOrigin::Command),
    ]);

    assert_eq!(
        console.typed().collect::<Vec<_>>(),
        ["BED_MESH_CLEAR", "G28"]
    );
}

fn pressed_or_not(console: &Console) -> Vec<(&str, bool)> {
    console
        .entries()
        .map(|entry| (entry.text.as_str(), entry.is_pressed))
        .collect()
}

#[test]
fn a_press_is_still_one_after_a_store_that_no_longer_meets_the_known_lines() {
    let mut console = Console::new(10);

    console.command(NOON, "M84", Origin::Pressed);
    console.response(NOON, "// off");
    console.store_asked();
    console.seed(vec![
        said_at(NOON, "M84", GcodeOrigin::Command),
        said_at(NOON, "// something else", GcodeOrigin::Response),
    ]);

    assert_eq!(
        pressed_or_not(&console),
        [("M84", true), ("something else", false)]
    );
}

#[test]
fn a_press_is_still_one_where_the_store_meets_the_known_lines() {
    let mut console = Console::new(10);

    console.command(NOON, "M84", Origin::Pressed);
    console.response(NOON, "// off");
    console.store_asked();
    console.seed(vec![
        said_at(NOON, "M84", GcodeOrigin::Command),
        said_at(NOON, "// off", GcodeOrigin::Response),
        said_at(NOON, "// more", GcodeOrigin::Response),
    ]);
    console.seed(vec![
        said_at(NOON, "M84", GcodeOrigin::Command),
        said_at(NOON, "// something else", GcodeOrigin::Response),
    ]);

    assert_eq!(
        pressed_or_not(&console),
        [("M84", true), ("something else", false)]
    );
}

#[test]
fn the_same_text_typed_and_pressed_keeps_each_its_own() {
    let mut console = Console::new(10);
    let later = NOON + Duration::from_secs(30);
    let ahead = Duration::from_secs(1);

    console.command(NOON, "G28", Origin::Typed);
    console.command(later, "G28", Origin::Pressed);
    console.store_asked();
    console.seed(vec![
        said_at(NOON + ahead, "G28", GcodeOrigin::Command),
        said_at(later + ahead, "G28", GcodeOrigin::Command),
    ]);

    assert_eq!(pressed_or_not(&console), [("G28", false), ("G28", true)]);
    assert_eq!(console.typed().collect::<Vec<_>>(), ["G28"]);
}

#[test]
fn a_press_known_once_marks_the_nearest_stored_line_alone() {
    let mut console = Console::new(10);
    let before = NOON.checked_sub(Duration::from_secs(60)).unwrap();

    console.command(NOON, "M84", Origin::Pressed);
    console.store_asked();
    console.seed(vec![
        said_at(before, "M84", GcodeOrigin::Command),
        said_at(NOON, "M84", GcodeOrigin::Command),
        said_at(NOON + Duration::from_hours(1), "M84", GcodeOrigin::Command),
    ]);

    assert_eq!(
        pressed_or_not(&console),
        [("M84", false), ("M84", true), ("M84", false)]
    );
}

#[test]
fn what_was_pressed_before_the_first_store_is_read_is_not_taken_for_typed() {
    let mut console = Console::new(10);

    console.command(NOON, "M84", Origin::Pressed);
    console.command(NOON, "G28", Origin::Typed);
    console.store_asked();
    console.seed(vec![
        said_at(NOON, "BED_MESH_CLEAR", GcodeOrigin::Command),
        said_at(NOON, "M84", GcodeOrigin::Command),
        said_at(NOON, "G28", GcodeOrigin::Command),
    ]);

    assert_eq!(
        console.typed().collect::<Vec<_>>(),
        ["BED_MESH_CLEAR", "G28"]
    );
}
