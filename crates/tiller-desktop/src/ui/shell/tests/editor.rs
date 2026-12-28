use std::{fmt::Write as _, time::Duration};

use gpui::{
    ClipboardItem, Entity, EntityInputHandler as _, Focusable as _, Modifiers, MouseButton,
    MouseDownEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    TestBackgroundExecutorExt as _, point, px, size,
};
use serde_json::json;
use tiller_client::{Editor, Page};

use super::{BETWEEN_LOOKS, Bench, server::Server};
use crate::ui::pages::EditorPage;

const CUBE: &str = "G28\nM190 S60\nG1 X10 F3000\n";
const COLD_CUBE: &str = "G28\nM140 S60\nG1 X10 F3000\n";
const MACROS: &str =
    "[printer]\nkinematics: cartesian\n\n[gcode_macro PARK]\ngcode:\n    G91\n    G1 Z10\n";
const OURS: &str = "tiller_settings";
const ROW: f32 = 20.0;

impl Bench {
    pub(super) fn with_the_cube(cx: &mut TestAppContext, server: &Server, text: &str) -> Self {
        server.keep("gcodes/cube.gcode", text);

        let mut bench = Self::live(cx, server);

        bench.click("files");
        bench.until("the folder is read", |bench| bench.shows("file cube.gcode"));
        bench.edit_from_the_menu();
        bench
    }

    fn edit_from_the_menu(&mut self) {
        let row = self.window.debug_bounds("file cube.gcode").unwrap();

        self.press_the_right_button(row.center());
        self.click("Edit");
        self.until_as_time_goes_by("the text is open", |bench| {
            bench.edited(Editor::is_open) == Some(true)
        });
    }

    fn press_the_right_button(&mut self, at: Point<Pixels>) {
        self.window
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        self.window
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        self.settle();
    }

    fn editor_page(&self) -> Option<Entity<EditorPage>> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone()?;

            page.read(cx).editor().cloned()
        })
    }

    pub(super) fn edited<T>(&self, look: impl FnOnce(&Editor) -> T) -> Option<T> {
        let page = self.editor_page()?;

        Some(
            self.window
                .read(|cx| look(page.read(cx).editing().read(cx).editor())),
        )
    }

    fn written(&self) -> String {
        self.edited(|editor| {
            let text = editor.text();
            let bytes = text.pieces(0..text.len()).collect::<Vec<_>>().concat();

            String::from_utf8(bytes).unwrap()
        })
        .unwrap_or_default()
    }

    fn chosen(&self) -> Option<String> {
        self.edited(Editor::copied).flatten()
    }

    pub(super) fn until_as_time_goes_by(&mut self, what: &str, holds: impl Fn(&mut Self) -> bool) {
        self.until(what, |bench| {
            bench
                .window
                .executor()
                .advance_clock(Duration::from_millis(20));
            holds(bench)
        });
    }

    fn place_in_the_text(&mut self, row: usize, byte: usize) -> Point<Pixels> {
        self.settle();

        let page = self.editor_page().unwrap();

        self.window.read(|cx| {
            let code = page.read(cx).paper().read(cx).code().read(cx);

            code.painted().unwrap().place_of(row, byte).unwrap()
        })
    }

    fn press_times(&mut self, at: Point<Pixels>, times: usize) {
        self.window.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: at,
            click_count: times,
            ..Default::default()
        });
        self.window.simulate_event(MouseUpEvent {
            button: MouseButton::Left,
            position: at,
            click_count: times,
            ..Default::default()
        });
        self.settle();
    }

    fn text_has_the_focus(&mut self) -> bool {
        let page = self.editor_page().unwrap();

        self.window.update(|window, cx| {
            let code = page.read(cx).paper().read(cx).code();

            code.focus_handle(cx).is_focused(window)
        })
    }

    fn compose(&mut self, text: &str) {
        let page = self.editor_page().unwrap();

        self.window.update(|window, cx| {
            let code = page.read(cx).paper().read(cx).code().clone();

            code.update(cx, |code, cx| {
                code.replace_and_mark_text_in_range(None, text, None, window, cx);
            });
        });
        self.settle();
    }

    pub(super) fn type_text(&mut self, text: &str) {
        self.window.simulate_input(text);
        self.settle();
    }

    fn saves(&mut self, server: &Server, path: &'static str, text: &str) {
        self.until_as_time_goes_by("the text is saved", |bench| {
            assert_eq!(bench.edited(Editor::question).flatten(), None);

            server.kept(path).as_deref() == Some(text)
                && bench.edited(Editor::is_unsaved) == Some(false)
        });
    }
}

#[gpui::test]
fn a_stranger_finds_how_to_wait_for_the_bed_and_saves_it(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, COLD_CUBE);

    assert!(bench.text_has_the_focus());

    bench.press("down end");
    bench.click("What should happen?");
    bench.type_text("wait for the bed");
    bench.until("the instruction is found", |bench| {
        bench.shows("Put it in: M190 S60")
    });
    bench.click("Put it in: M190 S60");

    assert!(bench.text_has_the_focus());
    assert_eq!(bench.written(), "G28\nM140 S60\nM190 S60\nG1 X10 F3000\n");
    assert_eq!(bench.chosen().as_deref(), Some("60"));

    bench.type_text("70");
    bench.press("ctrl-s");
    bench.saves(
        &server,
        "gcodes/cube.gcode",
        "G28\nM140 S60\nM190 S70\nG1 X10 F3000\n",
    );

    assert_eq!(server.heard_of("upload").len(), 1);
}

#[gpui::test]
fn six_hundred_degrees_typed_for_sixty_are_asked_about_before_anything_is_saved(
    cx: &mut TestAppContext,
) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("down end");
    bench.type_text("0");
    bench.press("ctrl-s");
    bench.until_as_time_goes_by("the mistake is asked about", |bench| {
        bench.question().is_some()
    });

    assert_eq!(server.heard_of("upload").len(), 0);
    assert!(bench.focus_is_in_the_dialog());

    bench.press("escape");

    assert_eq!(bench.question(), None);
    assert!(bench.text_has_the_focus());

    bench.press("end backspace ctrl-s");
    bench.saves(&server, "gcodes/cube.gcode", CUBE);
}

#[gpui::test]
fn a_question_answered_with_yes_saves_what_was_asked_about(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("down end");
    bench.type_text("0");
    bench.press("ctrl-s");
    bench.until_as_time_goes_by("the mistake is asked about", |bench| {
        bench.question().is_some()
    });

    let yes = bench
        .edited(|editor| editor.question().unwrap().yes)
        .unwrap();

    bench.click(String::leak(yes));
    bench.saves(
        &server,
        "gcodes/cube.gcode",
        "G28\nM190 S600\nG1 X10 F3000\n",
    );
}

#[gpui::test]
fn the_configuration_opens_from_files_and_restarts_klipper_only_after_a_yes(
    cx: &mut TestAppContext,
) {
    let server = Server::that_knows_its_limits();

    server.keep("config/printer.cfg", MACROS);

    let mut bench = Bench::live(cx, &server);

    bench.click("files");
    bench.until("the roots are there", |bench| bench.shows("Place Config"));
    bench.click("Place Config");
    bench.until("the configuration is there", |bench| {
        bench.shows("file printer.cfg")
    });

    let row = bench.window.debug_bounds("file printer.cfg").unwrap();

    bench.press_the_right_button(row.center());
    bench.click("Edit");
    bench.until_as_time_goes_by("the file is open", |bench| {
        bench.edited(Editor::is_open) == Some(true)
    });
    bench.press("ctrl-end");
    bench.type_text("max: 10");
    bench.press("ctrl-s");
    bench.saves(&server, "config/printer.cfg", &format!("{MACROS}max: 10"));
    bench.click("Restart Klipper");

    assert_eq!(server.heard("printer.restart"), 0);

    bench.click("Restart");
    bench.until("klipper is told", |_| server.heard("printer.restart") == 1);
}

#[gpui::test]
fn a_macro_is_opened_from_the_dashboard_changed_and_saved(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();

    server.keep("config/printer.cfg", MACROS);

    let mut bench = Bench::live(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.click("Edit PARK");
    bench.until_as_time_goes_by("the macro is open", |bench| {
        bench.edited(Editor::is_open) == Some(true)
    });

    assert!(bench.written().contains("G1 Z10"));

    bench.press("ctrl-end");
    bench.press("up end");
    bench.type_text(" F600");

    let changed = bench.written();

    bench.press("ctrl-s");
    bench.until_as_time_goes_by("the macro is saved or asked about", |bench| {
        bench.question().is_some() || bench.edited(Editor::is_unsaved) == Some(false)
    });

    if let Some(yes) = bench.edited(Editor::question).flatten() {
        bench.click(String::leak(yes.yes));
    }

    bench.until_as_time_goes_by("the macro is saved", |bench| {
        bench.edited(Editor::is_unsaved) == Some(false)
    });

    let kept = server.kept("config/printer.cfg").unwrap();

    assert!(
        kept.starts_with("[printer]\nkinematics: cartesian\n"),
        "{kept}"
    );
    assert!(kept.contains("F600"), "{kept}");
    assert!(changed.contains("F600"), "{changed}");

    bench.click("← Dashboard");

    assert!(bench.editor_page().is_none());
    assert!(bench.shows("macro PARK"));
}

#[gpui::test]
fn words_are_typed_undone_and_done_again(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.type_text("; hello");
    bench.press("enter");

    assert_eq!(bench.written(), format!("; hello\n{CUBE}"));

    bench.press("ctrl-z ctrl-z");

    assert_ne!(bench.written(), format!("; hello\n{CUBE}"));

    bench.press("ctrl-shift-z ctrl-shift-z");

    assert_eq!(bench.written(), format!("; hello\n{CUBE}"));

    bench.click("Undo");

    assert_eq!(bench.written(), format!("; hello{CUBE}"));
    assert!(bench.text_has_the_focus());
}

#[gpui::test]
fn text_is_chosen_with_the_keys_and_with_the_mouse(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("shift-down");

    assert_eq!(bench.chosen().as_deref(), Some("G28\n"));

    bench.press("ctrl-shift-end");

    assert_eq!(bench.chosen().as_deref(), Some(CUBE));

    let word = bench.place_in_the_text(2, 4);

    bench.press_times(word, 1);

    assert_eq!(bench.chosen(), None);

    bench.press_times(word, 2);

    assert_eq!(bench.chosen().as_deref(), Some("X10"));

    bench.press_times(word, 3);

    assert_eq!(bench.chosen().as_deref(), Some("G1 X10 F3000\n"));

    let (from, to) = (bench.place_in_the_text(0, 1), bench.place_in_the_text(1, 4));

    bench
        .window
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    bench.settle();

    assert_eq!(bench.chosen().as_deref(), Some("28\nM190"));
}

#[gpui::test]
fn dragging_past_the_edge_goes_on_through_the_text_until_let_go(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let long = "G1 X10\n".repeat(400);

    let mut bench = Bench::with_the_cube(cx, &server, &long);

    let from = bench.place_in_the_text(2, 0);
    let area = bench.window.debug_bounds("code").unwrap();

    let below = point(from.x, area.bottom() + px(60.0));

    bench
        .window
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    bench
        .window
        .simulate_mouse_move(below, MouseButton::Left, Modifiers::default());

    bench.until_as_time_goes_by("the text moves along", |bench| {
        bench.edited(|editor| editor.scroll().top()).unwrap() > 60.0
    });
    bench
        .window
        .simulate_mouse_up(below, MouseButton::Left, Modifiers::default());
    bench.settle();

    let chosen = bench.chosen().unwrap().len();
    let top = bench.edited(|editor| editor.scroll().top()).unwrap();

    for _ in 0..20 {
        bench.window.executor().advance_clock(BETWEEN_LOOKS * 10);
        bench.settle();
    }

    assert!(chosen > 60 * 7);
    assert_eq!(bench.chosen().unwrap().len(), chosen);
    assert!((bench.edited(|editor| editor.scroll().top()).unwrap() - top).abs() < f64::EPSILON);
}

#[gpui::test]
fn the_wheel_and_the_thumb_move_the_text_and_leave_the_caret(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let long = "G1 X10\n".repeat(1000);

    let mut bench = Bench::with_the_cube(cx, &server, &long);

    bench.settle();

    let area = bench.window.debug_bounds("code").unwrap();

    bench.window.simulate_event(ScrollEvent {
        position: area.center(),
        delta: ScrollDelta::Lines(point(0.0, -3.0)),
        ..Default::default()
    });
    bench.settle();

    assert!((bench.edited(|editor| editor.scroll().top()).unwrap() - 3.0).abs() < 0.001);

    let on_the_track = point(area.right() - px(5.0), area.bottom() - px(4.0));

    bench
        .window
        .simulate_click(on_the_track, Modifiers::default());
    bench.settle();

    assert!(bench.edited(|editor| editor.scroll().top()).unwrap() > 900.0);
    assert_eq!(bench.edited(|editor| editor.caret().head()), Some(0));
}

#[gpui::test]
fn a_long_line_is_followed_sideways(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let long = format!("; {}\nG28\n", "a word ".repeat(1500));

    let mut bench = Bench::with_the_cube(cx, &server, &long);

    bench.press("end");

    let area = bench.window.debug_bounds("code").unwrap();

    let end = bench.place_in_the_text(0, long.lines().next().unwrap().len());

    assert!(area.contains(&end), "{end:?} in {area:?}");

    let word = end - point(px(20.0), px(0.0));

    bench.press_times(word, 2);

    assert_eq!(bench.chosen().as_deref(), Some("word"));

    bench.press("home");

    let start = bench.place_in_the_text(0, 0);

    assert!(area.contains(&start), "{start:?} in {area:?}");
}

#[gpui::test]
fn an_input_method_writes_into_the_text_only_once_it_is_done(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.type_text("; ");
    bench.compose("に");
    bench.compose("にほ");

    assert_eq!(bench.written(), format!("; にほ{CUBE}"));

    bench.type_text("日本");

    assert_eq!(bench.written(), format!("; 日本{CUBE}"));

    bench.press("backspace");

    assert_eq!(bench.written(), format!("; 日{CUBE}"));
}

#[gpui::test]
fn the_menu_of_the_text_copies_cuts_and_pastes(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    let word = bench.place_in_the_text(2, 4);

    bench.press_times(word, 2);
    bench.press_the_right_button(word);

    assert_eq!(bench.chosen().as_deref(), Some("X10"));

    bench.click("Cut");

    assert_eq!(bench.written(), "G28\nM190 S60\nG1  F3000\n");
    assert!(bench.text_has_the_focus());

    let start = bench.place_in_the_text(0, 0);

    bench.press_the_right_button(start);
    bench.click("Paste");

    assert_eq!(bench.written(), "X10G28\nM190 S60\nG1  F3000\n");

    bench.window.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("M400\r\nM114\r\n".to_owned()));
    });
    bench.press("ctrl-home ctrl-v");

    assert!(bench.written().starts_with("M400\nM114\nX10G28\n"));

    bench.press("ctrl-a ctrl-c");

    let copied = bench
        .window
        .update(|_, cx| cx.read_from_clipboard().unwrap().text());

    assert_eq!(copied, Some(bench.written()));
}

#[gpui::test]
fn a_suggestion_is_reached_with_the_arrows_and_taken_with_enter(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("end enter");
    bench.type_text("bed");

    assert!(bench.shows("Suggestions"));

    bench.press("down");

    let reached = bench
        .edited(|editor| {
            let suggestions = editor.suggestions();

            suggestions.list()[suggestions.reached().unwrap()]
                .name
                .clone()
        })
        .unwrap();

    bench.press("enter");

    assert!(bench.written().starts_with(&format!("G28\n{reached}")));

    bench.type_text("; bed");
    bench.press("escape");

    assert!(!bench.shows("Suggestions"));
}

#[gpui::test]
fn tab_leaves_the_text_unless_a_suggestion_was_reached(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("tab");

    assert!(!bench.text_has_the_focus());
    assert_eq!(bench.written(), CUBE);

    bench.press("shift-tab");

    assert!(bench.text_has_the_focus());

    bench.press("end enter");
    bench.type_text("bed");
    bench.press("down tab");

    assert!(bench.text_has_the_focus());
    assert!(!bench.written().contains("\nbed\n"));
}

#[gpui::test]
fn something_is_found_and_gone_through(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, "G1 X1\nG1 X2\nG1 X1\n");

    bench.press("ctrl-f");
    bench.type_text("x1");
    bench.until_as_time_goes_by("both are found", |bench| {
        bench
            .edited(Editor::search_in_words)
            .flatten()
            .is_some_and(|words| words.contains('2'))
    });
    bench.press("enter");

    let first = bench.edited(|editor| editor.caret().range()).unwrap();

    bench.press("enter");

    let second = bench.edited(|editor| editor.caret().range()).unwrap();

    assert_ne!(first, second);
    assert_eq!(bench.chosen().as_deref(), Some("X1"));

    bench.press("shift-enter");

    assert_eq!(bench.edited(|editor| editor.caret().range()), Some(first));

    bench.click("Match upper and lower case");
    bench.until_as_time_goes_by("nothing is found", |bench| {
        !bench
            .edited(Editor::search_in_words)
            .flatten()
            .is_some_and(|words| words.contains('2'))
    });
    bench.click("Put away");

    assert!(!bench.shows("Next"));
    assert!(bench.text_has_the_focus());
}

#[gpui::test]
fn a_mistake_is_told_gone_to_and_mended(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, "G28\nM109 S200\nG01 X10 F3000\nM140 S600\n");

    bench.until_as_time_goes_by("the mistakes are told", |bench| {
        bench.edited(Editor::has_mistakes) == Some(true)
    });

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));

    let mistakes = bench.edited(Editor::mistakes).unwrap();
    let placed = mistakes.iter().find(|one| one.line.is_some()).unwrap();
    let mended = mistakes.iter().find_map(|one| one.fix.clone());

    bench.click(String::leak(placed.place.clone()));

    assert!(bench.text_has_the_focus());
    assert!(bench.edited(|editor| editor.caret().head()).unwrap() > 0);

    if let Some(label) = mended {
        let before = bench.written();

        bench.click(String::leak(label));

        assert_ne!(bench.written(), before);
    }
}

#[gpui::test]
fn unsaved_text_holds_back_everything_that_would_lose_it(cx: &mut TestAppContext) {
    let first = Server::that_knows_its_limits();
    let second = Server::that_knows_its_limits();

    first.keep("gcodes/cube.gcode", CUBE);

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.title() == "Ready · Printer 0"
    });
    bench.click("files");
    bench.until("the folder is read", |bench| bench.shows("file cube.gcode"));
    bench.edit_from_the_menu();
    bench.type_text("; mine");

    for way_out in ["dashboard", "← G-codes", "All printers"] {
        if way_out == "All printers" {
            bench.click("Printers");
        }

        bench.click(way_out);

        assert_eq!(
            bench.question().as_deref(),
            Some("Printer 0 · Leave cube.gcode without saving?"),
            "{way_out}"
        );

        bench.press("escape");

        assert!(bench.written().starts_with("; mine"), "{way_out}");
    }

    assert!(!bench.window.simulate_close());

    bench.settle();

    assert!(bench.question().is_some());

    bench.click("Stay");
    bench.click("Printers");
    bench.click("Printer 1");

    assert!(bench.question().is_some());
    assert_eq!(bench.title(), "Ready · Printer 0");

    bench.click("Leave");
    bench.until("the second is followed", |bench| {
        bench.title() == "Ready · Printer 1"
    });

    assert!(bench.editor_page().is_none());
    assert_eq!(first.heard_of("upload").len(), 0);
}

#[gpui::test]
fn a_window_closes_at_once_over_a_text_that_is_saved(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let bench = Bench::with_the_cube(cx, &server, CUBE);

    assert!(bench.window.simulate_close());
}

#[gpui::test]
fn the_text_outlives_a_connection_that_was_lost(cx: &mut TestAppContext) {
    let mut server = Server::that_knows_its_limits();

    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.type_text("; mine");
    bench.press("enter");
    server.go_away();
    bench.until("the connection is lost", |bench| {
        bench.phase() != Some(tiller_client::Phase::Live)
    });

    assert_eq!(bench.written(), format!("; mine\n{CUBE}"));

    server.come_back();
    bench.until("the printer is followed again", |bench| {
        bench.window.executor().advance_clock(BETWEEN_LOOKS);
        bench.phase() == Some(tiller_client::Phase::Live)
    });
    bench.press("ctrl-s");
    bench.saves(&server, "gcodes/cube.gcode", &format!("; mine\n{CUBE}"));
}

#[gpui::test]
fn the_stop_key_stops_the_printer_and_writes_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("shift-escape");
    bench.hears_no_more_stops_than(&server, 1);

    assert_eq!(bench.written(), CUBE);
}

#[gpui::test]
fn a_file_that_is_gone_is_told_and_tried_again(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();

    server.keep("gcodes/cube.gcode", CUBE);

    let mut bench = Bench::live(cx, &server);

    bench.click("files");
    bench.until("the folder is read", |bench| bench.shows("file cube.gcode"));
    server.refuse("server.files.get_directory", "The disk is asleep");

    let row = bench.window.debug_bounds("file cube.gcode").unwrap();

    bench.press_the_right_button(row.center());
    bench.click("Edit");
    bench.until("the refusal is told", |bench| bench.shows("Try again"));

    server.refuse("nothing", "");
    bench.click("Try again");
    bench.until_as_time_goes_by("the text is open", |bench| bench.written() == CUBE);
}

#[gpui::test]
fn in_a_small_window_the_cards_lie_over_the_text_and_are_put_away(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    assert!(bench.shows("card What this line does"));

    bench.window.simulate_resize(size(px(720.0), px(560.0)));
    bench.settle();

    assert!(!bench.shows("card What this line does"));
    assert!(bench.shows("hint"));

    bench.click("hint");

    assert!(bench.shows("card What this line does"));

    bench.click("Put away");

    assert!(!bench.shows("card What this line does"));
    assert!(bench.text_has_the_focus());

    bench.click("What should happen?");
    bench.type_text("home all");

    assert!(bench.shows("card What should happen?"));

    bench.press("escape");

    assert!(!bench.shows("card What should happen?"));
    assert!(bench.text_has_the_focus());

    let code = bench.window.debug_bounds("code").unwrap();

    assert!(code.bottom() < px(560.0));
    assert!(code.size.height >= px(160.0));
}

#[gpui::test]
fn what_the_check_found_fits_a_small_window_and_the_find_bar_waits_behind_it(
    cx: &mut TestAppContext,
) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.window.simulate_resize(size(px(720.0), px(560.0)));
    bench.settle();

    let found = bench.window.debug_bounds("mistakes-in-words").unwrap();

    assert!(found.right() < px(720.0));

    bench.press("ctrl-f");

    assert!(bench.shows("Next"));

    bench.click("mistakes-in-words");

    assert!(bench.shows("card What the check found"));
    assert!(!bench.shows("Next"));

    bench.click("Find in the text");

    assert!(!bench.shows("card What the check found"));
    assert!(bench.shows("Next"));
}

#[gpui::test]
fn only_the_rows_in_sight_of_a_long_text_are_drawn(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut long = String::new();

    for number in 0..20_000 {
        writeln!(long, "G1 X{number}").unwrap();
    }

    let mut bench = Bench::with_the_cube(cx, &server, &long);

    bench.press("ctrl-end");

    let area = bench.window.debug_bounds("code").unwrap();

    let page = bench.editor_page().unwrap();
    let rows = bench.window.read(|cx| {
        let code = page.read(cx).paper().read(cx).code().read(cx);

        code.painted().unwrap().rows.len()
    });
    let fit = f32::from(area.size.height) / ROW;

    #[allow(clippy::cast_precision_loss)]
    let drawn = rows as f32;

    assert!(drawn <= fit + 2.0, "{rows} rows in {fit}");
}

#[gpui::test]
fn a_check_is_switched_off_and_a_test_of_ones_own_is_kept(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::live(cx, &server);

    bench.click("settings");
    bench.window.simulate_resize(size(px(1280.0), px(3200.0)));
    bench.until("the settings are read", |bench| {
        bench.shows("card What is checked")
    });

    bench.click(tiller_client::Check::ALL[0].title());
    bench.until("the check is switched off", |_| {
        server.kept_in(OURS)["checks"]["switched_off"]
            .as_object()
            .is_some_and(|off| off.values().any(|is_off| *is_off == json!(true)))
    });

    bench.click("New test");
    bench.click("What it is about Bed at most");
    bench.type_text("a lot");
    bench.click("Save");

    assert!(bench.question().is_some());

    bench.click("Bed at most, °C");
    bench.press("ctrl-a");
    bench.type_text("80");
    bench.press("enter");
    bench.until("the test is kept", |bench| {
        bench.question().is_none() && bench.shows("Delete Bed at most 80 °C")
    });

    server.keep_in(OURS, json!({}));
    server.tells_that_the_settings_changed();
    bench.until("it is gone as it was deleted elsewhere", |bench| {
        !bench.shows("Delete Bed at most 80 °C")
    });
}

#[gpui::test]
fn the_way_back_leads_to_the_folder_of_the_file(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.click("← G-codes");

    assert!(bench.editor_page().is_none());
    assert!(bench.shows("file cube.gcode"));

    let page = bench
        .window
        .read(|cx| bench.shell.read(cx).desk.read(cx).page());

    assert_eq!(page, Page::Files);
}

#[gpui::test]
fn tab_through_many_mistakes_leaves_each_in_sight_and_the_page_where_it_is(
    cx: &mut TestAppContext,
) {
    let server = Server::that_knows_its_limits();
    let text = (0..40).fold(String::new(), |mut text, number| {
        writeln!(text, "NO_SUCH_MACRO_{number}").unwrap();
        text
    });

    let mut bench = Bench::with_the_cube(cx, &server, &text);

    bench.window.simulate_resize(size(px(1280.0), px(720.0)));
    bench.until_as_time_goes_by("the mistakes are told", |bench| {
        bench.edited(Editor::has_mistakes) == Some(true)
    });

    assert!(bench.goes_round_in_sight("tab", "beside") > 10);
    assert!(bench.goes_round_in_sight("shift-tab", "beside") > 10);
    assert_eq!(bench.page_scroll().offset().y, px(0.0));
}

#[gpui::test]
fn a_cameras_settings_open_over_unsaved_text_only_once_it_may_go(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    let desk = bench.window.read(|cx| bench.shell.read(cx).desk.clone());

    bench.type_text("; mine");

    for (answer, opened) in [("emergency-stop", None), ("Leave", Some("nozzle"))] {
        bench
            .window
            .update(|_, cx| desk.update(cx, |desk, cx| desk.open_a_camera("nozzle", cx)));
        bench.settle();

        assert_eq!(
            bench.question().as_deref(),
            Some("Leave cube.gcode without saving?")
        );

        bench.click(answer);
        bench.press("escape");

        assert_eq!(bench.question(), None);
        assert_eq!(
            bench
                .window
                .read(|cx| desk.read(cx).camera_set_up().map(str::to_owned))
                .as_deref(),
            opened
        );
        assert_eq!(
            bench.edited(Editor::is_unsaved) == Some(true),
            opened.is_none()
        );
    }
}

#[gpui::test]
fn a_changed_file_is_saved_beside_the_first_from_the_keys(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();
    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.type_text("; mine");
    bench.press("enter");
    bench.press("ctrl-shift-s");

    assert!(bench.shows("name of the file"));

    bench.press("escape");

    assert!(!bench.shows("name of the file"));
    assert!(bench.text_has_the_focus());

    bench.press("ctrl-shift-s");
    bench.press("enter");
    bench.saves(&server, "gcodes/cube-2.gcode", &format!("; mine\n{CUBE}"));

    assert_eq!(server.kept("gcodes/cube.gcode").as_deref(), Some(CUBE));
    assert!(!bench.shows("name of the file"));
    assert_eq!(
        bench.edited(|editor| editor.title().to_owned()).as_deref(),
        Some("cube-2.gcode")
    );
}

#[gpui::test]
fn a_macro_that_comes_out_past_the_axis_is_told_at_its_line(cx: &mut TestAppContext) {
    let server = Server::that_knows_its_limits();

    server.keep(
        "config/printer.cfg",
        "[gcode_macro PARK]\ngcode:\n    {% set z = 500 %}\n    G90\n    G1 Z{z}\n",
    );
    server.renders_macros_as(json!({"done": [
        {"text": "G90", "written_in_line": 2},
        {"text": "G1 Z500", "written_in_line": 3}
    ]}));

    let mut bench = Bench::live(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.click("Edit PARK");
    bench.until_as_time_goes_by("the macro is tried out", |bench| {
        bench
            .edited(|editor| {
                editor
                    .mistakes()
                    .iter()
                    .any(|mistake| mistake.line == Some(3) && mistake.title.contains("500"))
            })
            .unwrap_or_default()
    });

    assert_eq!(server.heard_of("tiller.macros.try_out").len(), 1);
}
