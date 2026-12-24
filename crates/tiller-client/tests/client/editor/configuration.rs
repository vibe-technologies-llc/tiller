use tiller_client::{Action, CodeInk, EditorDeed, Subject};

use super::Desk;

const MAIN: &str = "config/printer.cfg";
const MACROS: &str = "config/macros/park.cfg";
const PRINTER: &str = "[include macros/*.cfg]\n[printer]\nkinematics: none\n";
const PARKING: &str = "\
[gcode_macro PARK]
description: Out of the way
gcode:
    {% set z = 10 %}
    G1 Z{z}

[gcode_macro BEEP]
gcode:
    M300
";

fn desk() -> Desk {
    let mut desk = Desk::with(&[(MAIN, PRINTER), (MACROS, PARKING)]);

    desk.open(Subject::Macro {
        name: "PARK".to_owned(),
    });

    assert_eq!(desk.editor.blank(desk.now), None);

    desk
}

#[test]
fn the_text_of_a_macro_is_found_through_the_includes_and_coloured_as_one() {
    let mut desk = desk();

    assert_eq!(desk.text(), "    {% set z = 10 %}\n    G1 Z{z}\n");
    assert_eq!(desk.row(1).spans.last().unwrap().ink, CodeInk::Templates);
}

#[test]
fn a_macro_is_put_back_where_it_was_and_the_rest_of_the_file_stays() {
    let mut desk = desk();

    desk.editor.go_to_line(3);
    desk.editor.type_text("G28 X");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.editor.question(), None);
    assert_eq!(
        desk.on_the_printer(MACROS),
        PARKING.replace("G1 Z{z}\n", "G1 Z{z}\n    G28 X\n")
    );
    assert_eq!(
        desk.says(),
        "Saved. Klipper goes by it once it is restarted."
    );
    assert_eq!(desk.editor.after_saving(), Some(Action::RestartKlipper));
    assert_eq!(desk.on_the_printer(MAIN), PRINTER);
}

#[test]
fn the_caret_stays_behind_its_word_when_a_macro_is_indented_and_ended_for_saving() {
    let mut desk = desk();

    desk.editor.go_to_line(3);
    desk.editor.type_text("G28 X");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();
    desk.editor.type_text(" Y");

    assert_eq!(desk.row(3).text, "    G28 X Y");
}

#[test]
fn what_others_changed_around_a_macro_is_kept_without_a_question() {
    let mut desk = desk();

    desk.somebody_else_writes(MACROS, &PARKING.replace("M300", "M300 S440"));
    desk.editor.go_to_line(3);
    desk.editor.type_text("    M84");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.editor.question(), None);
    assert!(desk.on_the_printer(MACROS).contains("M300 S440"));
    assert!(desk.on_the_printer(MACROS).contains("    M84\n"));
}

#[test]
fn a_macro_somebody_else_changed_is_asked_about() {
    let mut desk = desk();

    desk.somebody_else_writes(MACROS, &PARKING.replace("G1 Z{z}", "G1 Z5"));
    desk.editor.go_to_line(3);
    desk.editor.type_text("    M84");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.editor.question().unwrap().title, "Replace PARK?");
    assert_eq!(desk.uploads, 0);

    desk.editor.answer(true, &desk.session);
    desk.work();

    assert!(desk.on_the_printer(MACROS).contains("G1 Z{z}\n    M84\n"));
}

#[test]
fn a_template_that_does_not_close_is_told_while_typing() {
    let mut desk = desk();

    desk.editor.go_to_line(3);
    desk.editor.type_text("    {% if z %}");
    desk.rest();

    assert_eq!(desk.mistakes().len(), 1, "{:?}", desk.mistakes());
    assert_eq!(desk.mistakes()[0].0, Some(3));
}

#[test]
fn a_macro_that_is_nowhere_says_so() {
    let mut desk = Desk::with(&[(MAIN, "[printer]\nkinematics: none\n")]);

    desk.open(Subject::Macro {
        name: "PARK".to_owned(),
    });

    assert_eq!(
        desk.editor.blank(desk.now).unwrap().words,
        "Klipper's configuration has no macro PARK with a text of its own."
    );
}

#[test]
fn a_text_nobody_can_explain_yet_is_still_edited_and_saved() {
    let mut desk = Desk::with(&[(MAIN, PRINTER)]);

    desk.open(Subject::Configuration(super::path(MAIN)));
    desk.editor.type_text("# mine\n");
    desk.rest();
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.on_the_printer(MAIN), format!("# mine\n{PRINTER}"));
    assert_eq!(desk.row(1).spans[0].ink, CodeInk::Plain);
    assert_eq!(desk.mistakes(), []);
}
