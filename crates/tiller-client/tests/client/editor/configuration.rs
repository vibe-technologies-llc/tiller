use serde_json::json;
use tiller_client::{
    Action, CaretStep, CodeInk, CodeLanguage, EditorDeed, FileDeed, Reason, Subject,
};

use super::{Desk, path};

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

fn configuration(text: &str) -> Desk {
    let mut desk = Desk::with(&[(MAIN, text)]);

    let file = path(MAIN);

    assert!(
        FileDeed::with_one(&desk.session, &file)
            .iter()
            .any(|offered| offered.deed == FileDeed::Edit && offered.refused.is_none())
    );

    desk.open(Subject::of_a_file(&file).unwrap());
    desk.rest();
    desk
}

#[test]
fn the_files_page_offers_configuration_and_plain_text_only_in_the_right_root() {
    for name in ["config/printer.cfg", "config/extras/Klipper.CONF"] {
        assert_eq!(
            Subject::of_a_file(&path(name)).unwrap().language(),
            CodeLanguage::Configuration
        );
    }

    for name in [
        "config/options.ini",
        "config/notes.txt",
        "config/example.toml",
    ] {
        assert_eq!(
            Subject::of_a_file(&path(name)).unwrap().language(),
            CodeLanguage::Unexplained
        );
    }

    for name in [
        "gcodes/printer.cfg",
        "config/image.png",
        "config/archive.zip",
    ] {
        assert_eq!(Subject::of_a_file(&path(name)), None);
    }

    let desk = configuration("not\0text");

    assert!(desk.editor.blank(desk.now).unwrap().words.contains("text"));
}

#[test]
fn sections_settings_pins_numbers_comments_and_templates_have_their_own_inks() {
    let mut desk = configuration(
        "[stepper_x]\nstep_pin = ^!mcu:PA3 ; driver\nposition_max: 250# limit\n[gcode_macro PARK]\ngcode:\n  {% if params.X %}\n  G1 X{params.X} F600\n  {% endif %}\n",
    );

    assert_eq!(desk.row(1).spans[0].ink, CodeInk::Macros);
    assert_eq!(desk.row(2).spans[0].ink, CodeInk::Movement);
    assert!(
        desk.row(2)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Extrusion)
    );
    assert!(
        desk.row(3)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Numbers)
    );
    assert_eq!(desk.row(3).spans.last().unwrap().ink, CodeInk::Quiet);
    assert_eq!(desk.row(6).spans.last().unwrap().ink, CodeInk::Templates);
    assert!(
        desk.row(7)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Movement)
    );
    assert!(
        desk.row(7)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Templates)
    );
    assert!(desk.mistakes().is_empty(), "{:?}", desk.mistakes());

    desk.editor.press_at(6, 3, false);

    assert!(desk.editor.explanation().unwrap().title.contains("G1"));
    assert!(
        desk.editor
            .refuses(EditorDeed::Format, &desk.session)
            .is_some()
    );
}

#[test]
fn the_check_follows_indentation_and_points_into_the_macro_in_file_lines() {
    let mut desk = configuration(
        "speed: 10\n[plugin]\nunknown=ok\n\tother: ignored\nbroken\n[plugin]\n[include gone.cfg]\n[include optional*.cfg]\n[gcode_macro WAIT]\ngcode: M190 S600\n  {% if params.X %}\n  G1 X10\n[fan]\npin: PA3\n",
    );

    let lines: Vec<_> = desk
        .mistakes()
        .iter()
        .filter_map(|(line, _)| *line)
        .collect();

    assert_eq!(lines, [1, 4, 5, 6, 7, 10, 11], "{:?}", desk.mistakes());
    assert_eq!(desk.row(10).mistakes.len(), 1);
    assert!(
        desk.mistakes()
            .iter()
            .any(|(_, words)| words.contains("600"))
    );
    assert!(!desk.editor.mistakes_in_words().contains("safe"));

    desk.editor.type_text("#");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    let question = desk.editor.question().unwrap();

    assert!(question.consequence.contains("Klipper refuses it"));
    assert_eq!(desk.uploads, 0);
}

#[test]
fn changes_keep_the_line_endings_and_wait_for_a_restart_even_during_a_print() {
    let original = "[printer]\r\nkinematics: none\r\nmax_velocity = 25";
    let mut desk = configuration(original);

    desk.report(&json!({"print_stats":{"state":"printing","filename":"printer.cfg"}}));
    desk.editor.go_to_line(3);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("0");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.on_the_printer(MAIN), format!("{original}0"));
    assert_eq!(desk.editor.after_saving(), Some(Action::RestartKlipper));
    assert_eq!(
        desk.session.offer(&Action::RestartKlipper).reason(),
        Some(&Reason::Printing)
    );

    desk.report(&json!({"print_stats":{"state":"standby"}}));

    assert_eq!(desk.session.offer(&Action::RestartKlipper).reason(), None);
}

#[test]
fn pending_settings_and_a_changed_file_each_need_their_own_yes() {
    let mut desk = configuration(PRINTER);

    desk.report(&json!({"configfile":{"save_config_pending":true}}));
    desk.editor.type_text("# mine\n");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert!(
        desk.editor
            .question()
            .unwrap()
            .consequence
            .contains("SAVE_CONFIG")
    );
    assert_eq!(desk.uploads, 0);

    desk.somebody_else_writes(MAIN, "[fan]\n");
    desk.editor.answer(true, &desk.session);
    desk.work();

    assert_eq!(
        desk.editor.question().unwrap().title,
        "Replace printer.cfg?"
    );
    assert_eq!(desk.uploads, 0);

    desk.editor.answer(false, &desk.session);
    desk.work();

    assert_eq!(desk.on_the_printer(MAIN), "[fan]\n");
}

#[test]
fn the_block_klipper_saved_moves_with_the_file_but_an_edit_is_asked_about() {
    let original = "[probe]\n\n#*# <---------------------- SAVE_CONFIG ---------------------->\n#*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.\n#*#\n#*# [probe]\n#*# z_offset = 1.25\n";
    let mut desk = configuration(original);

    assert_eq!(desk.row(3).spans[0].ink, CodeInk::Marks);
    assert_eq!(desk.mistakes(), []);

    desk.editor.type_text("# mine\n");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.on_the_printer(MAIN), format!("# mine\n{original}"));

    desk.editor.go_to_line(8);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("1");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.mistakes()[0].0, Some(8));
    assert!(
        desk.editor
            .question()
            .unwrap()
            .consequence
            .contains("saved by Klipper")
    );
    assert_eq!(desk.uploads, 1);

    let damaged = configuration(&format!("{original}pin: PA3\n"));

    assert_eq!(damaged.mistakes()[0].0, Some(8));
}

#[test]
fn suggestions_come_from_the_sections_and_options_the_printer_loaded() {
    let mut desk = configuration("");

    desk.editor.type_text("[stepper_");

    let found = desk
        .editor
        .suggestions()
        .list()
        .iter()
        .position(|one| one.name == "stepper_x")
        .unwrap();

    assert!(desk.editor.take_a_suggestion(found));

    desk.editor.enter();
    desk.editor.type_text("position_ma");

    assert!(desk.editor.take_a_suggestion(0));
    assert_eq!(desk.text(), "[stepper_x]\nposition_max: ");
}

#[test]
fn a_file_that_became_read_only_is_not_written_or_opened_for_writing() {
    let mut desk = configuration(PRINTER);

    desk.permissions = "r";
    desk.editor.type_text("# mine\n");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert!(desk.says().contains("read only"));
    assert_eq!(desk.uploads, 0);

    desk.open(Subject::of_a_file(&path(MAIN)).unwrap());

    assert!(!desk.editor.is_open());
    assert!(
        desk.editor
            .blank(desk.now)
            .unwrap()
            .words
            .contains("read only")
    );
}

#[test]
fn the_same_size_a_fraction_of_a_millisecond_later_is_a_clash_too() {
    let mut desk = configuration(PRINTER);

    desk.somebody_else_writes(MAIN, &PRINTER.replace("none", "core"));
    desk.files.get_mut(MAIN).unwrap().modified = 1_000.000_1;
    desk.editor.type_text("# mine\n");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(
        desk.editor.question().unwrap().title,
        "Replace printer.cfg?"
    );
    assert_eq!(desk.uploads, 0);
}

#[test]
fn plain_text_in_config_is_saved_without_checking_it_or_offering_a_restart() {
    let name = "config/notes.txt";
    let mut desk = Desk::with(&[(name, "not a setting")]);

    desk.open(Subject::of_a_file(&path(name)).unwrap());
    desk.editor.type_text("Still ");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.on_the_printer(name), "Still not a setting");
    assert_eq!(desk.editor.after_saving(), None);
    assert_eq!(desk.mistakes(), []);
}

#[test]
fn a_jump_into_a_long_macro_follows_the_option_even_after_it_changes() {
    let source = format!(
        "[gcode_macro DRAW]\ngcode:\n{}",
        "    G1 X{params.X} F600\n".repeat(2000)
    );
    let mut desk = configuration(&source);

    desk.editor.go_to_line(1900);

    assert!(
        desk.row(1900)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Templates)
    );

    desk.editor.go_to_line(2);
    desk.editor.type_text("other_thing");
    desk.editor.go_to_line(1900);

    assert!(
        !desk
            .row(1900)
            .spans
            .iter()
            .any(|span| span.ink == CodeInk::Templates)
    );
}
