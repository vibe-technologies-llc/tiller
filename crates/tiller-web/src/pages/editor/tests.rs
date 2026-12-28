use serde_json::{Value, json};
use tiller_client::{CaretStep, EditorDeed, EditorReason, FilePath, Session, ViewerError};

use super::{field::Menu, pointer::Spot, typed::Stroke, *};
use crate::{
    bench::Bench,
    browser::{Answered, Posting, Stream},
    routes::Departure,
};

const CUBE: &str = "G28\nM190 S60\nG1 X10 F3000\n";
const MACROS: &str = "[gcode_macro PARK]\ngcode:\n    G91\n    G1 Z10\n";
const FOLDER: &str = "server.files.get_directory";

struct Page {
    bench: Bench,
    paper: Paper,
}

fn status() -> Value {
    json!({
        "print_stats": {"filename": "", "state": "standby"},
        "configfile": {"settings": {
            "printer": {"kinematics": "cartesian", "max_velocity": 300.0, "max_accel": 3000.0},
            "extruder": {"min_temp": 5.0, "max_temp": 280.0, "min_extrude_temp": 170.0},
            "heater_bed": {"min_temp": 0.0, "max_temp": 110.0},
            "gcode_macro PARK": {"gcode": "G91\nG1 Z10"},
            "stepper_z": {"position_min": -3.0, "position_max": 200.0}
        }},
        "gcode_macro PARK": {}
    })
}

fn folder(name: &str, size: usize) -> Value {
    json!({
        "dirs": [],
        "files": [{"filename": name, "modified": 1000.0, "size": size, "permissions": "rw"}],
        "disk_usage": {"total": 1000, "used": 10, "free": 990},
        "root_info": {"name": "gcodes", "permissions": "rw"}
    })
}

fn cube() -> Subject {
    Subject::Gcode(FilePath::of_a_gcode("cube.gcode").unwrap())
}

impl Page {
    fn beside(mut bench: Bench, name: &str, text: &str) -> Self {
        bench.answers(FOLDER, folder(name, text.len()));

        let paper = Paper::on(EditorDesk::new(bench.link));

        Self { bench, paper }
    }

    fn of_a_file(text: &'static str) -> Self {
        let page = Self::beside(Bench::with(status()), "cube.gcode", text);

        Stream::serves(Ok(vec![Ok(text)]));
        page.desk().open(cube());
        page.settle();

        assert!(page.is_open());

        page
    }

    fn desk(&self) -> EditorDesk {
        self.paper.desk()
    }

    fn settle(&self) {
        for _ in 0..3 {
            self.bench.answer_everything();
            self.desk().enter_once_let_in();
            self.desk().go_on();
        }
    }

    fn is_open(&self) -> bool {
        self.desk().read(Editor::is_open)
    }

    fn text(&self) -> String {
        self.desk().read(|editor| {
            let text = editor.text();

            String::from_utf8(text.pieces(0..text.len()).collect::<Vec<_>>().concat()).unwrap()
        })
    }

    fn write_at_the_end_of(&self, line: usize, text: &str) {
        self.desk().turn(|editor| {
            editor.go_to_line(line);
            editor.go(CaretStep::LineEnd, false);
            editor.input(None, text);
        });
    }

    fn save(&self) {
        self.paper.typing.press(Stroke::Chord('s', false));
        self.settle();
    }

    fn asks(&self) -> Option<String> {
        self.desk()
            .read(|editor| editor.question().map(|question| question.title))
    }

    fn says(&self) -> Option<String> {
        self.desk()
            .read(|editor| editor.saving(since_the_epoch()).map(|saving| saving.words))
    }

    fn answer(&self, is_agreed: bool) {
        self.desk()
            .change(|editor, session| editor.answer(is_agreed, session));
        self.settle();
    }
}

fn let_the_upload_end(root: &str, path: &str) -> String {
    let posted = Posting::all().pop().unwrap();
    let body = json!({
        "action": "create_file",
        "item": {"root": root, "path": path, "modified": 2000.0, "size": posted.bytes.len()},
        "print_started": false,
        "print_queued": false
    });

    (posted.has_ended)(Answered {
        status: 201,
        body: body.to_string().into_bytes(),
    });

    assert_eq!(posted.address, "/server/files/upload");
    assert_eq!(posted.fields[0], ("root".to_owned(), root.to_owned()));

    String::from_utf8(posted.bytes).unwrap()
}

#[test]
fn a_file_is_opened_typed_into_and_saved() {
    let page = Page::of_a_file(CUBE);

    page.write_at_the_end_of(1, " X");
    page.save();

    let sent = let_the_upload_end("gcodes", "cube.gcode");

    assert_eq!(sent, "G28 X\nM190 S60\nG1 X10 F3000\n");
    assert_eq!(page.says().as_deref(), Some("Saved."));
    assert!(!page.desk().read(Editor::is_unsaved));
}

#[test]
fn a_bed_of_six_hundred_degrees_is_asked_about_before_anything_is_sent() {
    let page = Page::of_a_file(CUBE);

    page.write_at_the_end_of(2, "0");
    page.save();

    assert_eq!(page.asks().as_deref(), Some("Save cube.gcode as it is?"));
    assert!(Posting::all().is_empty());

    page.answer(false);

    assert_eq!(page.asks(), None);
    assert_eq!(page.desk().read(Editor::line_of_the_caret), 1);
    assert!(Posting::all().is_empty());

    page.save();
    page.answer(true);

    assert!(let_the_upload_end("gcodes", "cube.gcode").contains("M190 S600\n"));
}

#[test]
fn a_mistake_that_can_be_mended_is_mended_with_one_press() {
    let page = Page::of_a_file("G28\nG01 X10 F3000\nM104 S9000\n");

    page.paper.typing.does(EditorDeed::CheckAll);

    let mistakes = page.desk().read(Editor::mistakes);
    let mistake = mistakes
        .iter()
        .find(|mistake| mistake.fix.as_deref() == Some("Write G1"))
        .unwrap();

    page.desk().turn(|editor| editor.mend(mistake.index));

    assert_eq!(page.text(), "G28\nG1 X10 F3000\nM104 S9000\n");
}

#[test]
fn what_should_happen_is_found_and_put_in_with_its_value_chosen() {
    let page = Page::of_a_file("G28\n");
    let found = page
        .desk()
        .read(|editor| editor.look_up("wait for the bed"));
    let wait = found
        .iter()
        .find(|found| found.name == "M190")
        .unwrap()
        .clone();

    page.desk().turn(|editor| editor.put_in(&wait));

    assert_eq!(page.text(), format!("G28\n{}\n", wait.example));
    assert!(page.desk().read(|editor| editor.caret().has_a_selection()));
}

#[test]
fn a_configuration_opened_from_its_address_can_be_saved_and_klipper_restarted() {
    let page = Page::beside(Bench::with(status()), "printer.cfg", MACROS);

    let Route::Edit(subject) = Route::of("/edit/config/printer.cfg") else {
        panic!()
    };

    Stream::serves(Ok(vec![Ok(MACROS)]));
    page.desk().open(subject);
    page.settle();
    page.write_at_the_end_of(4, " F600");
    page.save();

    assert_eq!(
        let_the_upload_end("config", "printer.cfg"),
        MACROS.replace("Z10", "Z10 F600")
    );
    assert_eq!(
        page.desk().read(Editor::after_saving),
        Some(tiller_client::Action::RestartKlipper)
    );
}

#[test]
fn a_macro_is_saved_into_the_file_it_stands_in_and_asks_for_a_restart() {
    let page = Page::beside(Bench::with(status()), "printer.cfg", MACROS);

    Stream::serves(Ok(vec![Ok(MACROS)]));
    page.desk().open(Subject::Macro {
        name: "PARK".to_owned(),
    });
    page.settle();

    assert!(page.is_open(), "{:?}", page.text());

    page.write_at_the_end_of(1, " ; relative");
    Stream::serves(Ok(vec![Ok(MACROS)]));
    page.save();

    let sent = let_the_upload_end("config", "printer.cfg");

    assert!(sent.starts_with("[gcode_macro PARK]\n"), "{sent}");
    assert!(sent.contains("G91 ; relative\n"), "{sent}");
    assert!(page.desk().read(|editor| editor.after_saving().is_some()));
}

#[test]
fn leaving_with_unsaved_text_is_held_back_until_somebody_agrees() {
    let page = Page::of_a_file(CUBE);
    let away = Departure {
        path: "/console".to_owned(),
        is_a_way_back: false,
    };

    assert!(page.desk().lets_go(away.clone()));

    page.write_at_the_end_of(1, " X");

    assert!(!page.desk().lets_go(away.clone()));
    assert_eq!(page.desk().departing().get_untracked(), Some(away.clone()));

    page.desk().stay();

    assert_eq!(page.desk().departing().get_untracked(), None);
    assert!(page.is_open());

    page.desk().lets_go(away.clone());

    assert_eq!(page.desk().leave(), Some(away.clone()));
    assert!(!page.is_open());
    assert!(page.desk().lets_go(away));
}

#[test]
fn a_file_that_cannot_be_read_says_why_and_is_tried_again() {
    let page = Page::beside(Bench::with(status()), "cube.gcode", CUBE);
    let blank = || page.desk().read(|editor| editor.blank(since_the_epoch()));

    Stream::serves(Err(ViewerError::Gone));
    page.desk().open(cube());
    page.settle();

    assert!(blank().unwrap().can_be_tried_again);

    Stream::serves(Ok(vec![Ok(CUBE)]));
    try_again(page.desk());
    page.settle();

    assert!(blank().is_none());
    assert_eq!(page.text(), CUBE);
}

#[test]
fn a_page_loaded_at_the_address_of_a_text_opens_it_once_the_printer_is_there() {
    let page = Page::beside(Bench::with(status()), "cube.gcode", CUBE);

    page.bench.link.change(Session::closed);
    page.desk().open(cube());
    page.settle();

    assert!(!page.is_open());

    page.bench
        .link
        .change(|session| session.opened(since_the_epoch()));
    Stream::serves(Ok(vec![Ok(CUBE)]));
    page.settle();

    assert!(page.is_open());
}

#[test]
fn a_shortcut_that_cannot_be_followed_says_why_until_something_else_is_done() {
    let page = Page::of_a_file(CUBE);

    assert!(page.paper.typing.press(Stroke::Chord('s', false)));
    assert_eq!(
        page.desk().refused().get_untracked(),
        Some(EditorReason::NothingToSave.to_string())
    );

    page.write_at_the_end_of(1, " X");

    assert_eq!(page.desk().refused().get_untracked(), None);
    assert!(!page.paper.typing.press(Stroke::Chord('q', false)));
}

#[test]
fn keys_type_find_and_complete() {
    let page = Page::of_a_file(CUBE);
    let typing = page.paper.typing;

    assert!(typing.press(Stroke::Chord('f', false)));
    assert!(page.paper.is_finding.get_untracked());

    assert!(!typing.press(Stroke::Complete));

    page.write_at_the_end_of(3, "\nPA");
    page.desk().turn(|editor| editor.input(None, "R"));

    assert!(typing.press(Stroke::Complete));
    assert!(page.text().contains("PARK"));
}

#[test]
fn the_field_lies_under_the_pointer_until_the_next_key_or_wheel() {
    let page = Page::of_a_file(CUBE);
    let typing = page.paper.typing;
    let pointer = Spot { x: 200.0, y: 90.0 };

    page.desk().turn(Editor::select_all);
    typing.lie_under(pointer);

    assert_eq!(typing.menu.get_untracked(), Menu::UnderThePointer(pointer));
    assert_eq!(page.desk().read(Editor::copied).as_deref(), Some(CUBE));

    typing.put_the_menu_away();

    assert_eq!(typing.menu.get_untracked(), Menu::Shut);
}

#[test]
fn a_changed_file_is_saved_beside_the_first_from_the_keys_and_the_name_form() {
    let page = Page::of_a_file(CUBE);
    let typing = page.paper.typing;
    let proposed = || page.desk().read(|editor| editor.naming().cloned());

    page.write_at_the_end_of(1, " X");

    assert!(typing.press(Stroke::Chord('s', true)));

    let name = proposed().unwrap().proposed;

    assert_eq!(name, "cube-2.gcode");

    bar::save_under(page.paper, &name);
    page.settle();

    let sent = let_the_upload_end("gcodes", "cube-2.gcode");

    assert_eq!(sent, "G28 X\nM190 S60\nG1 X10 F3000\n");
    assert_eq!(proposed(), None);
    assert_eq!(page.desk().read(|editor| editor.title().to_owned()), name);
}

#[test]
fn a_macro_that_comes_out_past_the_axis_is_told_at_its_line() {
    let written = "[gcode_macro PARK]\ngcode:\n    {% set z = 500 %}\n    G90\n    G1 Z{z}\n";
    let mut bench = Bench::beside_tillerd(status());

    bench.answers(
        "tiller.macros.try_out",
        json!({
            "rendering": {"done": [
                {"text": "G90", "written_in_line": 2},
                {"text": "G1 Z500", "written_in_line": 3}
            ]},
            "report": {
                "findings": [],
                "left_out": 0,
                "lines": 2,
                "bytes": 0,
                "lines_too_long": 0,
                "is_complete": true,
                "knows_the_printer": true,
                "looked_at": [],
                "not_followed": [],
                "summary": ""
            }
        }),
    );

    let page = Page::beside(bench, "printer.cfg", written);

    Stream::serves(Ok(vec![Ok(written)]));
    page.desk().open(Subject::Macro {
        name: "PARK".to_owned(),
    });
    page.settle();

    let told = page.desk().read(Editor::mistakes);

    assert!(
        told.iter()
            .any(|mistake| mistake.line == Some(3) && mistake.title.contains("500")),
        "{told:?}"
    );
}

#[test]
fn a_long_line_of_mistakes_is_cut_short_and_never_widens_a_middling_window() {
    let rules = include_str!("../../../tiller.css");
    let sheet = "@media (max-width: 1199px) {\n  .editor-desk {";

    let (_, from_the_sheet) = rules.split_once(sheet).unwrap();
    let (middling, _) = from_the_sheet.split_once("\n@media").unwrap();

    assert!(middling.contains(".editor-found {\n    min-width: 0;\n    max-width: 100%;"));
    assert!(middling.contains(".editor-found .tipped {\n    display: block;"));
    assert!(
        middling.contains("overflow: hidden;\n    text-align: left;\n    text-overflow: ellipsis;")
    );
}
