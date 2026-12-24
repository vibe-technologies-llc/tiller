use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{CaretStep, EditorDeed, Subject};

use super::{Desk, NOW, TryOut};

const CONFIGURATION: &str = "config/printer.cfg";
const LIFT: &str = "\
[gcode_macro LIFT]
gcode:
    {% set z = 500 %}
    G90
    G1 Z{z} F600
";

fn comes_out_at(height: u32) -> TryOut {
    TryOut::ComesOutAs(json!({"done": [
        {"text": "G90", "written_in_line": 2},
        {"text": format!("G1 Z{height} F600"), "written_in_line": 3}
    ]}))
}

impl Desk {
    fn with_a_macro(try_out: TryOut) -> Self {
        let mut desk = Self::with(&[(CONFIGURATION, LIFT)]);

        desk.components = vec!["tiller"];
        desk.try_out = try_out;
        desk.session.closed();
        desk.session.opened(NOW);
        desk.converse();
        desk.open(Subject::Macro {
            name: "LIFT".to_owned(),
        });

        assert!(desk.editor.is_open());

        desk
    }

    fn wait(&mut self, rest: Duration) {
        self.now += rest;
        self.work();
    }

    fn past_the_axis(&self) -> Option<usize> {
        self.editor
            .mistakes()
            .into_iter()
            .find(|mistake| mistake.title.contains("500"))
            .and_then(|mistake| mistake.line)
    }

    fn answers(&mut self, id: u64, height: u32) {
        let TryOut::ComesOutAs(rendering) = comes_out_at(height) else {
            unreachable!();
        };

        self.hear(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": super::tried(&rendering)
        }));
        self.work();
    }

    fn change_and_save(&mut self) {
        self.editor.go_to_line(2);
        self.editor.go(CaretStep::LineEnd, false);
        self.editor.type_text(" ; up");
        self.editor.press(EditorDeed::Save, &self.session).unwrap();
        self.work();
    }
}

#[test]
fn a_macro_in_a_configuration_is_tried_out_alone_and_told_in_file_lines() {
    let mut desk = Desk::with_a_macro(comes_out_at(500));

    desk.tried.clear();
    desk.somebody_else_writes(CONFIGURATION, &format!("{LIFT}[mcu]\nserial: /dev/tty\n"));
    desk.open(Subject::of_a_file(&super::path(CONFIGURATION)).unwrap());
    desk.rest();

    let [(_, asked)] = desk.tried.as_slice() else {
        panic!("{:?}", desk.tried);
    };

    assert_eq!(asked["name"], "LIFT");
    assert_eq!(asked["gcode"], LIFT.split_once("gcode:\n").unwrap().1);
    assert_eq!(desk.past_the_axis(), Some(5), "{:?}", desk.mistakes());
    assert_eq!(desk.row(5).mistakes.len(), 1);
}

#[test]
fn a_macro_that_comes_out_past_the_axis_is_told_at_the_line_it_was_written_in() {
    let mut desk = Desk::with_a_macro(comes_out_at(500));

    let [(_, asked)] = desk.tried.as_slice() else {
        panic!("{:?}", desk.tried);
    };

    assert_eq!(asked["name"], Value::from("LIFT"));
    assert!(asked["gcode"].as_str().unwrap().contains("G1 Z{z} F600"));
    assert_eq!(desk.past_the_axis(), Some(3), "{:?}", desk.mistakes());

    desk.change_and_save();

    let question = desk.editor.question().unwrap();

    assert!(
        question.consequence.contains("(line\u{a0}3)"),
        "{}",
        question.consequence
    );
    assert_eq!(desk.tried.len(), 2);
}

#[test]
fn a_macro_is_tried_out_again_only_once_the_typing_rests() {
    let mut desk = Desk::with_a_macro(comes_out_at(500));

    desk.editor.type_text(" ");
    desk.work();
    desk.wait(Duration::from_millis(400));

    assert_eq!(desk.tried.len(), 1);

    desk.rest();

    assert_eq!(desk.tried.len(), 2);
    assert_eq!(desk.past_the_axis(), Some(3), "{:?}", desk.mistakes());
}

#[test]
fn a_server_that_is_not_ours_is_not_asked() {
    let mut desk = Desk::with_a_macro(comes_out_at(500));

    desk.components = Vec::new();
    desk.session.closed();
    desk.session.opened(desk.now);
    desk.converse();
    desk.editor.type_text(" ");
    desk.rest();

    assert_eq!(desk.tried.len(), 1);
    assert!(
        desk.editor.mistakes_in_words().contains("not tried out"),
        "{}",
        desk.editor.mistakes_in_words()
    );
}

#[test]
fn a_server_without_the_method_is_asked_once_and_the_text_is_checked_as_it_stands() {
    let mut desk = Desk::with_a_macro(TryOut::IsUnknown);

    desk.rest();

    assert_eq!(desk.tried.len(), 1);
    assert!(
        desk.editor.mistakes_in_words().contains("not tried out"),
        "{}",
        desk.editor.mistakes_in_words()
    );

    desk.editor.type_text(" ");
    desk.rest();

    assert_eq!(desk.tried.len(), 1);
}

#[test]
fn an_answer_that_does_not_come_holds_up_saving_for_a_few_seconds_at_most() {
    let mut desk = Desk::with_a_macro(TryOut::SaysNothing);

    desk.change_and_save();

    assert!(desk.editor.is_waiting_to_be_checked());
    assert_eq!(desk.editor.mistakes_in_words(), "Checking the whole text…");

    desk.rest();

    assert!(desk.now <= NOW + Duration::from_secs(8), "{:?}", desk.now);
    assert!(!desk.editor.is_unsaved());
    assert_eq!(desk.tried.len(), 1);
}

#[test]
fn a_late_answer_is_thrown_away_and_a_question_given_up_holds_nothing_up() {
    let mut desk = Desk::with_a_macro(TryOut::SaysNothing);

    desk.rest();

    let before = desk.now;

    desk.change_and_save();

    assert_eq!(desk.now, before);
    assert!(!desk.editor.is_unsaved());
    assert_eq!(desk.tried.len(), 1);

    desk.answers(desk.tried[0].0, 500);

    assert_eq!(desk.past_the_axis(), None, "{:?}", desk.mistakes());
}

#[test]
fn an_answer_about_an_older_text_is_thrown_away_and_the_newer_one_asked_about() {
    let mut desk = Desk::with_a_macro(TryOut::SaysNothing);

    desk.editor.type_text(" ");
    desk.work();
    desk.wait(Duration::from_millis(1500));

    assert_eq!(desk.tried.len(), 1);

    desk.try_out = comes_out_at(100);
    desk.answers(desk.tried[0].0, 500);

    assert_eq!(desk.tried.len(), 2);
    assert_eq!(desk.past_the_axis(), None, "{:?}", desk.mistakes());
}

#[test]
fn a_macro_is_tried_out_while_something_prints() {
    let mut desk = Desk::with_a_macro(comes_out_at(500));

    desk.report(&json!({
        "print_stats": {"state": "printing", "filename": "plates/cube.gcode"}
    }));
    desk.editor.type_text(" ");
    desk.editor
        .press(EditorDeed::CheckAll, &desk.session)
        .unwrap();
    desk.work();

    assert_eq!(desk.tried.len(), 2);
    assert_eq!(desk.past_the_axis(), Some(3), "{:?}", desk.mistakes());
}

#[test]
fn an_answer_that_comes_after_it_was_given_up_is_not_taken() {
    let mut desk = Desk::with_a_macro(TryOut::SaysNothing);

    desk.rest();
    desk.answers(desk.tried[0].0, 500);
    desk.rest();

    assert_eq!(desk.tried.len(), 1);
    assert_eq!(desk.past_the_axis(), None, "{:?}", desk.mistakes());
}
