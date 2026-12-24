use tiller_client::{
    CaretStep, CodeInk, Direction, EditorDeed, EditorRoom, EditorTask, Removal, Subject,
};

use super::{CUBE, Desk, PLATE, path};

#[test]
fn a_file_arrives_in_pieces_and_is_shown_before_all_of_it_is_there() {
    let mut desk = Desk::with(&[(PLATE, CUBE)]);

    desk.editor
        .open(&desk.session, Subject::of_a_file(&path(PLATE)).unwrap());
    desk.editor.go_on(&mut desk.session, desk.now);
    desk.converse();

    let work = desk.editor.go_on(&mut desk.session, desk.now);
    let [EditorTask::Fetch(fetch)] = work.tasks.as_slice() else {
        panic!("{:?}", work.tasks);
    };

    desk.editor.arrived(fetch.id, &CUBE.as_bytes()[..20]);
    desk.editor.type_text("x");

    let blank = desk.editor.blank(desk.now).unwrap();

    assert_eq!(blank.title, "Opening cube.gcode");
    assert!(blank.transfer.unwrap().fraction.unwrap() > 0.1);
    assert_eq!(desk.row(1).text, ";FLAVOR:Klipper");
    assert_eq!(desk.row(2).text, "M140");
    assert!(
        desk.editor
            .refuses(EditorDeed::Save, &desk.session)
            .is_some()
    );

    desk.editor.arrived(fetch.id, &CUBE.as_bytes()[20..]);
    desk.editor.fetched(fetch.id, Ok(()));
    desk.work();

    assert_eq!(desk.editor.blank(desk.now), None);
    assert_eq!(desk.text(), CUBE);
    assert!(!desk.editor.is_unsaved());
}

#[test]
fn a_row_is_coloured_and_carries_the_caret_the_selection_and_what_was_found() {
    let mut desk = Desk::opened(CUBE);

    desk.editor.press_at(6, 3, false);
    desk.editor.press_at(6, 6, true);
    desk.editor.look_for("x", false);

    let inks: Vec<_> = desk
        .row(7)
        .spans
        .into_iter()
        .map(|span| (span.range, span.ink))
        .collect();

    assert_eq!(
        inks,
        [
            (0..3, CodeInk::Movement),
            (3..4, CodeInk::Plain),
            (4..7, CodeInk::Numbers),
            (7..8, CodeInk::Plain),
            (8..9, CodeInk::Numbers),
        ]
    );
    assert_eq!(desk.row(6).spans[0].ink, CodeInk::Marks);

    let row = desk.row(7);

    assert_eq!(row.caret, Some(6));
    assert_eq!(row.selected, Some(3..6));

    desk.work();

    assert_eq!(desk.editor.search_in_words().as_deref(), Some("2 of 2"));
    assert_eq!(desk.row(7).found, vec![3..4; 1]);

    desk.editor.go_to_a_match(Direction::Forward);

    assert_eq!(desk.editor.search_in_words().as_deref(), Some("1 of 2"));
    assert_eq!(desk.row(5).selected, Some(3..4));
}

#[test]
fn a_degree_too_many_is_underlined_soon_after_typing_rests() {
    let mut desk = Desk::opened(CUBE);

    desk.rest();

    let found_at_first = desk.mistakes();

    desk.editor.go_to_line(2);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.type_text("0");
    desk.work();

    assert_eq!(desk.mistakes(), found_at_first);

    desk.rest();

    let mistakes = desk.editor.mistakes();
    let hot = mistakes
        .iter()
        .find(|mistake| mistake.line == Some(2))
        .unwrap();

    assert_eq!(hot.place, "Line 2");
    assert!(hot.title.contains("600"), "{}", hot.title);
    assert_eq!(desk.row(2).mistakes.len(), 1);

    desk.editor.remove(Removal::CharacterBefore);
    desk.rest();

    assert_eq!(desk.mistakes(), found_at_first);
}

#[test]
fn a_fix_is_pressed_and_undone_like_anything_else() {
    let mut desk = Desk::opened("G28\nG01 X10\n");

    desk.rest();

    let mistake = desk.editor.mistakes().remove(0);

    assert!(mistake.fix.is_some());

    desk.editor.mend(mistake.index);

    assert_eq!(desk.text(), "G28\nG1 X10\n");

    desk.editor.undo();

    assert_eq!(desk.text(), "G28\nG01 X10\n");
}

#[test]
fn what_should_happen_is_looked_up_and_put_in_at_the_caret() {
    let mut desk = Desk::opened(CUBE);

    let found = desk.editor.look_up("wait for the bed");

    assert_eq!(found[0].name, "M190");
    assert_eq!(found[0].ink, CodeInk::Heating);

    desk.editor.go_to_line(3);
    desk.editor.put_in(&found[0]);
    desk.editor.type_text("60");

    assert_eq!(desk.row(4).text, "M190 S60");

    desk.editor.undo();
    desk.editor.undo();

    assert_eq!(desk.text(), CUBE);

    let own = desk.editor.look_up("load filament");

    assert_eq!(own[0].name, "LOAD_FILAMENT");
    assert_eq!(own[0].summary, "Draws filament in until it comes out");
}

#[test]
fn what_is_under_the_caret_is_explained_in_words() {
    let mut desk = Desk::opened(CUBE);

    desk.editor.press_at(1, 1, false);

    let explained = desk.editor.explanation().unwrap();

    assert_eq!(explained.ink, CodeInk::Heating);
    assert!(explained.title.contains("M140"));
    assert!(explained.here.unwrap().contains("60"));

    desk.editor.press_at(5, 3, false);

    assert_eq!(desk.editor.explanation().unwrap().ink, CodeInk::Marks);
}

#[test]
fn names_are_suggested_while_typing_and_taken_with_their_parameters() {
    let mut desk = Desk::opened("");

    desk.editor.type_text("load");

    let names: Vec<_> = desk
        .editor
        .suggestions()
        .list()
        .iter()
        .map(|one| one.name.clone())
        .collect();

    assert!(names.contains(&"LOAD_FILAMENT".to_owned()), "{names:?}");

    desk.editor.go(CaretStep::Down, false);

    while desk.editor.suggestions().list()[desk.editor.suggestions().reached().unwrap()].name
        != "LOAD_FILAMENT"
    {
        desk.editor.go(CaretStep::Down, false);
    }

    desk.editor.enter();

    assert_eq!(desk.text(), "LOAD_FILAMENT ");
    assert_eq!(desk.editor.suggestions().list()[0].name, "LENGTH");

    desk.editor.enter();

    assert_eq!(desk.text(), "LOAD_FILAMENT \n");

    desk.editor.type_text("; load");

    assert!(!desk.editor.suggestions().is_open());
}

#[test]
fn the_endings_of_lines_are_kept_and_taken_up_by_what_is_typed_and_pasted() {
    let mut desk = Desk::opened("G28\r\n;a\r\nM84\r\n");

    desk.editor.go_to_line(2);
    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.enter();
    desk.editor.paste("G1 X1\nG1 X2\r\n");

    assert_eq!(desk.text(), "G28\r\n;a\r\nG1 X1\r\nG1 X2\r\n\r\nM84\r\n");

    desk.editor.select_all();

    assert_eq!(desk.editor.cut().unwrap().len(), 30);

    desk.editor.undo();
    desk.editor.undo();
    desk.editor.undo();

    assert_eq!(desk.text(), "G28\r\n;a\r\nM84\r\n");
}

#[test]
fn tidying_up_is_one_step_and_the_caret_stays_with_its_words() {
    let mut desk = Desk::opened("g1  x10   y5\n\n\n\n  m104  s200 ;hot\n");

    desk.editor.press_at(4, 9, false);
    desk.editor.format();
    desk.work();

    assert_eq!(desk.text(), "G1 X10 Y5\n\nM104 S200 ;hot\n");
    assert_eq!(
        desk.editor.place_in_words().as_deref(),
        Some("Line 3 of 4, column 7")
    );

    desk.editor.undo();

    assert_eq!(desk.text(), "g1  x10   y5\n\n\n\n  m104  s200 ;hot\n");
    assert!(!desk.editor.is_unsaved());

    desk.editor.press_at(0, 2, false);
    desk.editor.press_at(1, 0, true);
    desk.editor.format();
    desk.work();

    assert_eq!(desk.text(), "G1 X10 Y5\n\n\n\n  m104  s200 ;hot\n");
}

#[test]
fn an_input_method_composes_in_place_and_is_undone_as_one() {
    let mut desk = Desk::opened("; \n");

    desk.editor.go(CaretStep::LineEnd, false);
    desk.editor.compose(None, "n", Some(1..1));
    desk.editor.compose(None, "ni", Some(2..2));

    let window = desk.editor.input_window();

    assert_eq!(window.text, "; ni");
    assert_eq!(window.composed, Some(2..4));
    assert_eq!(desk.row(1).composed, Some(2..4));

    desk.editor.input(None, "你😀");

    let window = desk.editor.input_window();

    assert_eq!(desk.text(), "; 你😀\n");
    assert_eq!((window.selected, window.composed), (5..5, None));

    desk.editor.input(Some(3..5), "x");

    assert_eq!(desk.text(), "; 你x\n");

    while desk
        .editor
        .refuses(EditorDeed::Undo, &desk.session)
        .is_none()
    {
        desk.editor.undo();
    }

    assert_eq!(desk.text(), "; \n");
}

#[test]
fn the_caret_keeps_its_column_over_shorter_lines_and_stays_in_sight() {
    let long = "G1 X1 Y1 Z1 E1 F1\n";
    let text = format!("{long}\n{long}{}", "G28\n".repeat(200));
    let mut desk = Desk::opened(&text);

    desk.editor.press_at(0, 12, false);
    desk.editor.go(CaretStep::Down, false);
    desk.editor.go(CaretStep::Down, false);

    assert_eq!(desk.row(3).caret, Some(12));

    desk.editor.go(CaretStep::TextEnd, false);

    let last = desk.editor.rows().pop().unwrap();

    assert_eq!((last.number, last.caret), (204, Some(0)));

    desk.editor.drag_the_thumb_to(0.0);

    assert_eq!(desk.editor.rows()[0].number, 1);

    desk.editor.go(CaretStep::PageUp, true);

    assert!(desk.editor.rows().iter().any(|row| row.caret.is_some()));
}

#[test]
fn a_file_too_large_for_where_it_is_opened_is_refused_in_words() {
    let mut desk = Desk::with(&[(PLATE, CUBE)]);
    let large = "G28\n".repeat(20 * 1024 * 1024);

    desk.somebody_else_writes(PLATE, &large);
    desk.editor = tiller_client::Editor::within(EditorRoom::Phone);
    desk.open(Subject::of_a_file(&path(PLATE)).unwrap());

    let blank = desk.editor.blank(desk.now).unwrap();

    assert_eq!(blank.title, "cube.gcode was not opened");
    assert!(blank.words.contains("83.8 MB"), "{}", blank.words);
    assert!(blank.words.contains("desktop app"), "{}", blank.words);
}
