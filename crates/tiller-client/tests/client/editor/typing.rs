use std::sync::Arc;

use tiller_client::{
    CaretStep, CodeInk, Direction, Editor, EditorDeed, EditorKnowledge, EditorRoom, EditorTask,
    FoundInstruction, Removal, ShownRow, Subject,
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
fn a_press_on_a_row_in_sight_does_not_move_the_text_under_the_finger() {
    let mut desk = Desk::opened(&"G28 X\n".repeat(200));

    desk.editor.has_room_for(10.0);
    desk.editor.scroll_by(50.0);

    let top = desk.editor.scroll().top();

    desk.editor.press_at(50, 1, false);

    assert!((desk.editor.scroll().top() - top).abs() < f64::EPSILON);

    desk.editor.select_the_word_at(59, 1);

    assert!((desk.editor.scroll().top() - top).abs() < f64::EPSILON);

    desk.editor.select_the_line_at(59);

    assert!((desk.editor.scroll().top() - top).abs() < f64::EPSILON);

    desk.editor.press_at(60, 1, true);

    assert!((desk.editor.scroll().top() - top - 1.0).abs() < f64::EPSILON);
}

#[test]
fn what_is_chosen_is_counted_in_characters_and_then_in_lines() {
    let mut desk = Desk::opened("; 60 °C\nG28\nM84\n");

    let mut chosen = |from: (usize, usize), to: (usize, usize)| {
        desk.editor.press_at(from.0, from.1, false);
        desk.editor.press_at(to.0, to.1, true);

        desk.editor.place_in_words().unwrap()
    };

    assert_eq!(
        chosen((1, 0), (1, 1)),
        "Line 2 of 4, column 2, 1 character chosen"
    );
    assert_eq!(
        chosen((0, 5), (0, 8)),
        "Line 1 of 4, column 8, 2 characters chosen"
    );
    assert_eq!(
        chosen((0, 0), (1, 0)),
        "Line 2 of 4, column 1, 1 line chosen"
    );
    assert_eq!(
        chosen((0, 0), (1, 2)),
        "Line 2 of 4, column 3, 2 lines chosen"
    );
}

#[test]
fn a_file_too_large_for_where_it_is_opened_is_refused_in_words() {
    let mut desk = Desk::with(&[(PLATE, CUBE)]);
    let large = "G28\n".repeat(20 * 1024 * 1024);

    desk.somebody_else_writes(PLATE, &large);
    desk.editor = Editor::within(EditorRoom::Phone);
    desk.open(Subject::of_a_file(&path(PLATE)).unwrap());

    let blank = desk.editor.blank(desk.now).unwrap();

    assert_eq!(blank.title, "cube.gcode was not opened");
    assert!(blank.words.contains("83.8 MB"), "{}", blank.words);
    assert!(blank.words.contains("desktop app"), "{}", blank.words);
}

#[test]
fn a_phone_that_composes_every_word_is_still_offered_names_and_a_computer_is_not() {
    for (room, is_offered) in [(EditorRoom::Phone, true), (EditorRoom::Browser, false)] {
        let mut desk = Desk::with(&[(PLATE, CUBE)]);

        desk.editor = Editor::within(room);
        desk.editor
            .knows(Arc::new(EditorKnowledge::of(&desk.session)));
        desk.open(Subject::of_a_file(&path(PLATE)).unwrap());
        desk.editor.enter();
        desk.editor.go(CaretStep::Up, false);
        desk.editor.compose(None, "bed", Some(3..3));

        assert_eq!(desk.editor.suggestions().is_open(), is_offered, "{room:?}");

        if is_offered {
            desk.editor.take_a_suggestion(0);

            assert_eq!(desk.editor.input_window().composed, None);
            assert!(!desk.text().contains("bed\n"), "{}", desk.text());
        }
    }
}

#[test]
fn the_line_typed_on_stays_in_sight_when_a_keyboard_takes_half_the_room() {
    let mut desk = Desk::opened(&"G28\n".repeat(200));

    desk.editor.has_room_for(20.0);
    desk.editor.press_at(17, 0, false);
    desk.editor.has_room_for(6.0);

    assert!(desk.editor.rows().iter().any(|row| row.caret.is_some()));

    desk.editor.drag_the_thumb_to(1.0);
    desk.editor.has_room_for(4.0);

    assert!(desk.editor.rows().iter().all(|row| row.caret.is_none()));
}

#[test]
fn the_line_with_the_caret_is_told_to_whoever_does_not_see_it() {
    let mut desk = Desk::opened("G28\n\n\tM84 ;off\n");

    let told = [1, 2, 3].map(|line| {
        desk.editor.go_to_line(line);
        desk.editor.line_in_words()
    });

    assert_eq!(told, ["Line 1, G28", "Line 2, empty", "Line 3, M84 ;off"]);
}

#[test]
fn what_klipper_does_not_take_is_found_but_not_put_in() {
    let desk = Desk::opened(CUBE);

    let found = desk.editor.look_up("park head");
    let foreign = found.iter().find(|found| found.name == "G27").unwrap();
    let waits = &desk.editor.look_up("wait for the bed")[0];

    assert_eq!(foreign.refused(), Some(FoundInstruction::NOT_FOR_KLIPPER));
    assert_eq!((waits.name.as_str(), waits.refused()), ("M190", None));
}

#[test]
fn a_file_asked_for_before_the_printer_is_reached_is_opened_once_it_is() {
    let mut desk = Desk::with(&[(PLATE, CUBE)]);

    desk.session.closed();
    desk.open(Subject::of_a_file(&path(PLATE)).unwrap());

    assert_eq!(
        desk.editor.blank(desk.now).unwrap().title,
        "Opening cube.gcode"
    );

    desk.session.opened(desk.now);
    desk.converse();
    desk.work();

    assert_eq!(desk.text(), CUBE);
}

#[test]
fn the_examples_show_mistakes_a_selection_names_and_what_was_found() {
    let mut examples = Editor::examples();

    let mut rows = examples.iter_mut().map(|(_, editor)| {
        editor.has_room_for(20.0);
        (editor.rows(), editor.suggestions().is_open())
    });

    let mut has = |look: fn(&(Vec<ShownRow>, bool)) -> bool| look(&rows.next().unwrap());

    assert!(has(|(rows, _)| rows
        .iter()
        .any(|row| !row.mistakes.is_empty())));
    assert!(has(|(rows, _)| rows
        .iter()
        .any(|row| row.is_selected_to_the_edge)));
    assert!(has(|(_, is_offering)| *is_offering));
    assert!(has(|(rows, _)| rows
        .iter()
        .any(|row| !row.found.is_empty())));
    assert!(has(|(rows, _)| rows.len() == 5));
}

#[test]
fn a_press_for_a_menu_keeps_the_selection_it_is_on_and_else_moves_the_caret() {
    let mut desk = Desk::opened("G28\nG1 X10\nM84\n");

    desk.editor.press_at(0, 1, false);
    desk.editor.press_at(1, 2, true);

    let chosen = desk.editor.caret();

    desk.editor.press_for_a_menu(0, 1);
    desk.editor.press_for_a_menu(1, 0);
    desk.editor.press_for_a_menu(1, 2);

    assert_eq!(desk.editor.caret(), chosen);

    desk.editor.press_for_a_menu(1, 4);

    assert!(!desk.editor.caret().has_a_selection());
    assert_eq!(desk.editor.copied(), None);
    assert_eq!(desk.editor.line_of_the_caret(), 1);
}

#[test]
fn a_line_chosen_with_its_break_is_not_chosen_on_the_line_below() {
    let mut desk = Desk::opened("G28\nM84\n");

    desk.editor.select_the_line_at(0);
    desk.editor.press_for_a_menu(0, 3);

    assert_eq!(desk.editor.copied().as_deref(), Some("G28\n"));

    desk.editor.press_for_a_menu(1, 0);

    assert_eq!(desk.editor.copied(), None);
    assert_eq!(desk.editor.line_of_the_caret(), 1);
}
