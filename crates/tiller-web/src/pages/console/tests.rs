use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Action, ConsoleFilter, ConsoleInk, Session};

use super::{Desk, follow_the_lines};
use crate::{bench::Bench, parts::command_line::Prompt};

const RUN_GCODE: &str = "printer.gcode.script";

fn printer() -> Value {
    json!({
        "configfile": {"settings": {"gcode_macro load_filament": {
            "description": "Load filament",
            "gcode": "{% set length = params.LENGTH|default(50) %}"
        }}},
        "gcode_macro LOAD_FILAMENT": {},
        "print_stats": {"state": "standby"},
        "toolhead": {"homed_axes": "xyz"}
    })
}

fn at_the_desk() -> (Bench, Desk, Prompt) {
    let bench = Bench::with(printer());
    let desk = Desk::default();

    let prompt = desk.prompt(bench.link);

    (bench, desk, prompt)
}

fn type_in(prompt: Prompt, text: &str) {
    prompt.typed(text, text.len());
}

fn text(desk: Desk) -> String {
    desk.line.with_untracked(|line| line.text().to_owned())
}

fn say(bench: &Bench, line: &str) {
    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_gcode_response",
        "params": [line]
    }));
}

fn shown(bench: &Bench, desk: Desk) -> Vec<String> {
    let lines = follow_the_lines(bench.link, desk.filters.into()).get_untracked();

    lines
        .into_iter()
        .map(|serial| {
            bench
                .link
                .read(|session| session.console().entry(serial).unwrap().text.clone())
        })
        .collect()
}

#[test]
fn a_macro_is_found_by_a_part_of_its_name_and_taken_with_the_keyboard() {
    let (bench, desk, prompt) = at_the_desk();

    type_in(prompt, "filam");

    assert!(prompt.press("ArrowDown", false));
    assert!(prompt.press("Enter", false));
    assert_eq!(text(desk), "LOAD_FILAMENT ");
    assert_eq!(bench.answer_everything().len(), 0);

    assert!(prompt.press("Tab", false));
    assert_eq!(text(desk), "LOAD_FILAMENT LENGTH=");

    type_in(prompt, "LOAD_FILAMENT LENGTH=80");
    prompt.press("Enter", false);

    let sent = bench.answer_everything();

    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1["script"], "LOAD_FILAMENT LENGTH=80");
    assert_eq!(text(desk), "");
}

#[test]
fn a_typed_line_is_sent_as_it_was_written() {
    let (bench, _, prompt) = at_the_desk();
    let written = "  m117 Hot  ; żółty {x}";

    type_in(prompt, written);
    prompt.press("Enter", true);

    assert_eq!(bench.answer_everything().len(), 0);

    prompt.press("Enter", false);

    let sent = bench.answer_everything();

    assert_eq!(sent[0].0, RUN_GCODE);
    assert_eq!(sent[0].1["script"], written);
}

#[test]
fn escape_closes_the_suggestions_first_and_then_belongs_to_nobody() {
    let (_bench, desk, prompt) = at_the_desk();

    type_in(prompt, "filam");

    assert!(prompt.press("Escape", false));
    assert!(!prompt.press("Escape", false));
    assert!(!prompt.press("Tab", false));
    assert_eq!(text(desk), "filam");
}

#[test]
fn what_was_sent_comes_back_with_the_arrow_and_what_was_begun_after_it() {
    let (bench, desk, prompt) = at_the_desk();

    type_in(prompt, "G28");
    prompt.press("Enter", false);
    bench.answer_everything();
    type_in(prompt, "zz");
    prompt.press("ArrowUp", false);

    assert_eq!(text(desk), "G28");

    prompt.press("ArrowDown", false);

    assert_eq!(text(desk), "zz");
}

#[test]
fn a_filter_hides_the_reports_of_temperatures() {
    let (bench, desk, _) = at_the_desk();

    say(&bench, "B:60.0 /60.0 T0:214.9 /215.0");
    say(&bench, "echo: purging");

    assert_eq!(shown(&bench, desk).len(), 2);

    desk.filters
        .update(|filters| filters.turn(ConsoleFilter::Temperatures, true));

    assert_eq!(shown(&bench, desk), ["echo: purging"]);
}

#[test]
fn a_refusal_of_klippers_stands_out_and_is_told_once() {
    let (bench, desk, prompt) = at_the_desk();

    type_in(prompt, "G1 X10");
    prompt.press("Enter", false);

    let frame = bench.link.change(Session::next_frame).unwrap();
    let id = serde_json::from_str::<Value>(&frame).unwrap()["id"].clone();

    say(&bench, "!! Must home axis first");
    bench.hear(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": 400, "message": "Must home axis first"}
    }));

    let ink = bench.link.read(|session| {
        session
            .console()
            .entries()
            .next_back()
            .map(tiller_client::ConsoleEntry::ink)
    });

    assert_eq!(shown(&bench, desk), ["G1 X10", "Must home axis first"]);
    assert_eq!(ink, Some(ConsoleInk::Danger));
}

#[test]
fn a_typed_stop_goes_ahead_of_what_waits() {
    let (bench, _, prompt) = at_the_desk();

    bench.link.press(&Action::Jog {
        axis: tiller_client::Axis::X,
        millimetres: 1.0,
        speed: 100.0,
    });
    type_in(prompt, "M112");
    prompt.press("Enter", false);

    let sent = bench.answer_everything();

    assert_eq!(sent[0].0, "printer.emergency_stop");
}
