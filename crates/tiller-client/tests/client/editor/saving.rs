use serde_json::json;
use tiller_client::{CaretStep, EditorDeed, EditorReason, Reason, Subject, Uploads};

use super::{CUBE, Desk, PLATE, path};

const CALM: &str = "G28\nG1 X10 F3000\n";

impl Desk {
    fn changed(text: &str) -> Self {
        let mut desk = Self::opened(text);

        desk.editor.go_to_line(1);
        desk.editor.type_text("; mine");
        desk.editor.enter();
        desk
    }

    fn save(&mut self) {
        self.editor.press(EditorDeed::Save, &self.session).unwrap();
        self.work();
    }
}

#[test]
fn a_bed_far_too_hot_is_told_before_saving_and_saved_only_if_somebody_says_so() {
    let mut desk = Desk::opened(CUBE);

    desk.editor.go_to_line(2);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("0");
    desk.save();

    let question = desk.editor.question().unwrap();

    assert_eq!(question.title, "Save cube.gcode as it is?");
    assert!(
        question.consequence.contains("600") && question.consequence.contains("(line\u{a0}2)"),
        "{}",
        question.consequence
    );
    assert_eq!(desk.uploads, 0);

    desk.editor.answer(false, &desk.session);

    assert_eq!(desk.editor.question(), None);
    assert_eq!(desk.row(2).caret, Some(5));

    desk.work();

    assert_eq!(desk.uploads, 0);

    desk.save();
    desk.editor.answer(true, &desk.session);
    desk.work();

    assert!(desk.on_the_printer(PLATE).contains("M140 S600\n"));
    assert_eq!(desk.says(), "Saved.");
    assert!(!desk.editor.is_unsaved());
}

#[test]
fn what_somebody_else_changed_meanwhile_is_not_overwritten_without_a_yes() {
    let mut desk = Desk::changed(CALM);

    desk.somebody_else_writes(PLATE, "G28\n");
    desk.save();

    let question = desk.editor.question().unwrap();

    assert_eq!(question.title, "Replace cube.gcode?");
    assert_eq!(desk.on_the_printer(PLATE), "G28\n");

    desk.editor.answer(false, &desk.session);
    desk.work();

    assert_eq!(desk.uploads, 0);
    assert!(desk.editor.is_unsaved());

    desk.save();
    desk.editor.answer(true, &desk.session);
    desk.work();

    assert_eq!(desk.on_the_printer(PLATE), format!("; mine\n{CALM}"));

    desk.editor.paste("; again\n");
    desk.save();

    assert_eq!(desk.editor.question(), None);
    assert_eq!(desk.uploads, 2);
}

#[test]
fn a_no_about_somebody_elses_change_leaves_the_caret_where_it_was() {
    let mut desk = Desk::opened(CUBE);

    desk.editor.go_to_line(2);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("0");
    desk.editor.go_to_line(5);
    desk.somebody_else_writes(PLATE, "G28\n");
    desk.save();
    desk.editor.answer(true, &desk.session);
    desk.work();

    let question = desk.editor.question().unwrap();

    assert_eq!(question.title, "Replace cube.gcode?");

    desk.editor.answer(false, &desk.session);

    assert_eq!(desk.row(5).caret, Some(0));
    assert_eq!(desk.uploads, 0);
}

#[test]
fn a_file_that_is_gone_is_written_again_only_after_a_question() {
    let mut desk = Desk::changed(CALM);

    desk.files.clear();
    desk.save();

    assert_eq!(
        desk.editor.question().unwrap().title,
        "Save cube.gcode again?"
    );
}

#[test]
fn the_file_being_printed_is_not_saved_and_says_why() {
    let mut desk = Desk::changed(CALM);

    desk.report(&json!({
        "print_stats": {"state": "printing", "filename": "plates/cube.gcode"}
    }));

    assert_eq!(
        desk.editor.press(EditorDeed::Save, &desk.session),
        Err(Reason::BeingPrinted("cube.gcode".to_owned()))
    );
}

#[test]
fn a_print_begun_while_the_server_is_asked_still_stops_the_saving() {
    let mut desk = Desk::changed(CALM);

    desk.answers_directories = false;
    desk.save();
    desk.report(&json!({
        "print_stats": {"state": "printing", "filename": "plates/cube.gcode"}
    }));

    let folder = desk.directory("gcodes/plates");

    desk.hear_the_directory(&folder);
    desk.work();

    assert_eq!(desk.uploads, 0);
    assert_eq!(desk.says(), "Not saved. Cube.gcode is being printed.");
}

impl Desk {
    fn hear_the_directory(&mut self, folder: &serde_json::Value) {
        for id in 1..200 {
            self.session
                .received(
                    self.now,
                    &json!({"jsonrpc": "2.0", "id": id, "result": folder}).to_string(),
                )
                .ok();
        }
    }
}

#[test]
fn a_refusal_is_told_in_the_servers_words_and_nothing_counts_as_saved() {
    let mut desk = Desk::changed(CALM);

    desk.refuses_uploads = Some((507, "Not enough space on the disk"));
    desk.save();

    assert!(desk.says().contains("Not enough space on the disk"));
    assert!(desk.editor.is_unsaved());
    assert!(!desk.says().contains(Uploads::LOST));
}

#[test]
fn what_is_typed_while_it_is_saved_stays_unsaved() {
    let mut desk = Desk::changed(CALM);

    desk.answers_directories = false;
    desk.save();
    desk.editor.type_text("; later");
    desk.answers_directories = true;

    let folder = desk.directory("gcodes/plates");

    desk.hear_the_directory(&folder);
    desk.work();

    assert_eq!(desk.on_the_printer(PLATE), format!("; mine\n{CALM}"));
    assert!(desk.editor.is_unsaved());
    assert_eq!(
        desk.editor.leaving().unwrap().title,
        "Leave cube.gcode without saving?"
    );
}

#[test]
fn a_file_the_printer_adds_to_as_it_arrives_is_said_to_differ() {
    let mut desk = Desk::changed(CALM);

    desk.adds_on_arrival = b"; objects\n";
    desk.save();

    assert!(desk.says().contains("The printer added to the file"));

    desk.adds_on_arrival = b"";
    desk.editor.paste("; more\n");
    desk.save();

    assert_eq!(desk.editor.question(), None);
}

#[test]
fn another_name_is_taken_only_if_it_is_free_or_somebody_agrees() {
    let mut desk = Desk::changed(CALM);

    desk.somebody_else_writes("gcodes/plates/other.gcode", "G28\n");

    assert_eq!(
        desk.editor.save_as("cube.gcode", &desk.session),
        Err(Reason::SameName)
    );
    assert!(desk.editor.save_as("../cube.gcode", &desk.session).is_err());
    assert!(desk.editor.save_as("cube.txt", &desk.session).is_err());

    desk.editor.save_as("other.gcode", &desk.session).unwrap();
    desk.work();

    assert_eq!(
        desk.editor.question().unwrap().title,
        "Replace other.gcode?"
    );

    desk.editor.answer(false, &desk.session);
    desk.editor.save_as("new.gcode", &desk.session).unwrap();
    desk.work();

    assert_eq!(
        desk.on_the_printer("gcodes/plates/new.gcode"),
        format!("; mine\n{CALM}")
    );
    assert_eq!(desk.on_the_printer(PLATE), CALM);
    assert_eq!(desk.editor.title(), "new.gcode");
    assert_eq!(
        desk.editor.subject(),
        Some(&Subject::Gcode(path("gcodes/plates/new.gcode")))
    );
}

#[test]
fn bytes_that_are_no_text_survive_a_change_beside_them() {
    let mut desk = Desk::with(&[(PLATE, "")]);
    let written = b"G28\n; \xff\xc3( caf\xe9 \x00\t\r\nM84";

    desk.files.get_mut(PLATE).unwrap().bytes = written.to_vec();
    desk.open(Subject::of_a_file(&path(PLATE)).unwrap());

    assert_eq!(
        desk.row(2).text,
        "; \u{fffd}\u{fffd}( caf\u{fffd} \u{2400}    "
    );

    desk.editor.go_to_line(2);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("!");
    desk.save();

    let mut wanted = written.to_vec();

    wanted.insert(written.len() - 5, b'!');

    assert_eq!(desk.files[PLATE].bytes, wanted);
}

#[test]
fn a_file_that_changes_while_it_is_read_is_not_taken_for_whole() {
    let mut desk = Desk::with(&[(PLATE, CALM)]);

    desk.editor
        .open(&desk.session, Subject::of_a_file(&path(PLATE)).unwrap());
    desk.editor.go_on(&mut desk.session, desk.now);
    desk.converse();
    desk.somebody_else_writes(PLATE, "G28\n");
    desk.work();

    let blank = desk.editor.blank(desk.now).unwrap();

    assert!(blank.can_be_tried_again);
    assert!(blank.words.contains("changed while it was read"));

    desk.editor.try_again(&desk.session);
    desk.work();

    assert_eq!(desk.text(), "G28\n");
}

#[test]
fn nothing_is_saved_twice() {
    let mut desk = Desk::opened(CALM);

    assert_eq!(
        desk.editor.press(EditorDeed::Save, &desk.session),
        Err(EditorReason::NothingToSave.into())
    );
    assert_eq!(desk.editor.leaving(), None);
}

#[test]
fn a_check_nobody_wants_to_wait_for_is_passed_over() {
    let mut desk = Desk::changed(CUBE);

    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.editor.go_on(&mut desk.session, desk.now);

    assert!(desk.editor.is_waiting_to_be_checked());

    desk.editor.save_without_the_check(&desk.session);
    desk.work();

    assert_eq!(desk.on_the_printer(PLATE), format!("; mine\n{CUBE}"));
}
