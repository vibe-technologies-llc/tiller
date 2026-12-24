use serde_json::json;
use tiller_client::{EditorDeed, EditorReason, Reason, Subject};

use super::{CUBE, Desk, PLATE, path};

const SECOND: &str = "gcodes/plates/cube-2.gcode";

impl Desk {
    fn proposes(&mut self) -> String {
        self.editor
            .press(EditorDeed::SaveAs, &self.session)
            .unwrap();
        self.editor.naming().unwrap().proposed.clone()
    }

    fn saves_as(&mut self, name: &str) {
        self.editor.save_as(name, &self.session).unwrap();
        self.work();
    }
}

#[test]
fn a_name_beside_the_old_one_is_proposed_and_counted_up() {
    for (name, proposed) in [
        ("cube.gcode", "cube-2.gcode"),
        ("cube-2.gcode", "cube-3.gcode"),
        ("plate-2026.gcode", "plate-2026-2.gcode"),
    ] {
        let file = format!("gcodes/plates/{name}");
        let mut desk = Desk::with(&[(&file, CUBE)]);

        desk.open(Subject::of_a_file(&path(&file)).unwrap());

        assert_eq!(desk.proposes(), proposed);
    }
}

#[test]
fn an_unchanged_text_is_saved_beside_the_first_and_goes_on_from_there() {
    let mut desk = Desk::opened(CUBE);

    let name = desk.proposes();

    desk.saves_as(&name);

    assert_eq!(desk.editor.naming(), None);
    assert_eq!(desk.on_the_printer(SECOND), CUBE);
    assert_eq!(desk.on_the_printer(PLATE), CUBE);
    assert_eq!(desk.editor.title(), "cube-2.gcode");
    assert_eq!(desk.editor.subject(), Some(&Subject::Gcode(path(SECOND))));

    desk.editor.type_text("; second\n");
    desk.editor.press(EditorDeed::Save, &desk.session).unwrap();
    desk.work();

    assert_eq!(desk.on_the_printer(SECOND), format!("; second\n{CUBE}"));
    assert_eq!(desk.on_the_printer(PLATE), CUBE);
}

#[test]
fn a_name_that_is_taken_is_asked_about() {
    let mut desk = Desk::opened(CUBE);

    desk.somebody_else_writes(SECOND, "G28\n");
    desk.saves_as("cube-2.gcode");

    assert_eq!(
        desk.editor.question().unwrap().title,
        "Replace cube-2.gcode?"
    );
    assert_eq!(desk.on_the_printer(SECOND), "G28\n");

    desk.editor.answer(true, &desk.session);
    desk.work();

    assert_eq!(desk.on_the_printer(SECOND), CUBE);
}

#[test]
fn a_name_that_cannot_be_taken_says_why_before_anything_is_sent() {
    let desk = Desk::opened(CUBE);
    let problem = |name: &str| {
        desk.editor
            .problem_with_the_name(name, &desk.session)
            .map(|reason| reason.to_string())
    };

    assert_eq!(problem(" "), Some("It needs a name".to_owned()));
    assert_eq!(
        problem("cube.gcode"),
        Some("That is its name already".to_owned())
    );
    assert!(problem("../cube.gcode").is_some());
    assert!(problem("cube.txt").is_some());
    assert_eq!(problem("other.gcode"), None);
}

#[test]
fn a_file_being_printed_is_saved_under_another_name_but_not_under_its_own() {
    let mut desk = Desk::opened(CUBE);

    desk.report(&json!({
        "print_stats": {"state": "printing", "filename": "plates/cube.gcode"}
    }));

    assert_eq!(desk.editor.refuses(EditorDeed::SaveAs, &desk.session), None);

    desk.saves_as("cube-2.gcode");

    assert_eq!(desk.on_the_printer(SECOND), CUBE);

    desk.report(&json!({
        "print_stats": {"state": "printing", "filename": "plates/cube.gcode"}
    }));

    assert_eq!(
        desk.editor
            .problem_with_the_name("cube.gcode", &desk.session),
        Some(Reason::BeingPrinted("cube.gcode".to_owned()))
    );
}

#[test]
fn the_form_is_put_away_and_a_macro_has_none() {
    let mut desk = Desk::opened(CUBE);

    desk.proposes();
    desk.editor.call_off_naming();

    assert_eq!(desk.editor.naming(), None);
    assert!(
        desk.editor
            .deeds(&desk.session)
            .iter()
            .any(|shown| shown.deed == EditorDeed::SaveAs
                && shown.letter == Some('s')
                && shown.needs_shift)
    );

    desk.files.insert(
        "config/printer.cfg".to_owned(),
        super::Pretend {
            modified: 1000.0,
            bytes: b"[gcode_macro PARK]\ngcode:\n    G91\n".to_vec(),
        },
    );
    desk.open(Subject::Macro {
        name: "PARK".to_owned(),
    });

    assert!(desk.editor.is_open());
    assert!(
        desk.editor
            .deeds(&desk.session)
            .iter()
            .all(|shown| shown.deed != EditorDeed::SaveAs)
    );
    assert_eq!(
        desk.editor.press(EditorDeed::SaveAs, &desk.session),
        Err(EditorReason::OnlyAFile.into())
    );
}
