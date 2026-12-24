use tiller_gcode::check::Rendering;

use super::{
    CaretStep, CodeLanguage, Editor, EditorBlank, EditorRoom, EditorTask, ShownSaving, Stage,
    Subject, errand::Task, reading::Origin,
};
use crate::{FilePath, ShownTransfer, Tone};

const PLATE: &str = "gcodes/plates/cube.gcode";
const CUBE: &str = "\
;FLAVOR:Klipper
M140 S600
M190 S60
M109 S210
G28
G01 X10 Y10 Z0.2 F3000
;TYPE:Outer wall
G1 X20 E1
M106 S128
M117 Nearly there
";
const PARKING: &str = "    {% set z = 10 %}\n    G91\n    G1 Z{z} F600\n    G90\n";

impl Editor {
    pub fn examples() -> Vec<(&'static str, Self)> {
        let Some(plate) = FilePath::parse(PLATE) else {
            return Vec::new();
        };

        let file = |change: fn(&mut Self)| {
            let mut editor = Self::showing(Subject::Gcode(plate.clone()), plate.clone(), CUBE);

            change(&mut editor);
            editor
        };

        vec![
            (
                "A file with mistakes",
                file(|editor| editor.press_at(1, 6, false)),
            ),
            (
                "A selection over several lines",
                file(|editor| {
                    editor.press_at(4, 1, false);
                    editor.press_at(7, 5, true);
                }),
            ),
            (
                "Names suggested while typing",
                file(|editor| {
                    editor.go_to_line(5);
                    editor.go(CaretStep::LineEnd, false);
                    editor.enter();
                    editor.type_text("bed");
                    editor.go(CaretStep::Down, false);
                }),
            ),
            (
                "Something looked for",
                file(|editor| {
                    editor.look_for("x", false);
                    editor.finish_the_search();
                }),
            ),
            (
                "A macro",
                Self::showing(
                    Subject::Macro {
                        name: "PARK".to_owned(),
                    },
                    plate.clone(),
                    PARKING,
                ),
            ),
        ]
    }

    fn showing(subject: Subject, path: FilePath, text: &str) -> Self {
        let mut editor = Self::within(EditorRoom::Browser);

        editor.manuscript.arrive(text.as_bytes());
        editor.subject = Some(subject);
        editor.stage = Stage::Open {
            origin: Origin {
                path,
                version: None,
                around: None,
            },
            as_on_the_printer: editor.manuscript.text().clone(),
        };

        let task = if editor.language() == CodeLanguage::Macro {
            Task::CheckTheMacro(Rendering::NotHere)
        } else {
            Task::CheckTheFile
        };
        let check = editor.begin_the_check(task);

        editor.do_at_once(&check);
        editor
    }

    fn finish_the_search(&mut self) {
        let hunt = self.begin_the_search();

        self.do_at_once(&hunt);
    }

    fn do_at_once(&mut self, task: &EditorTask) {
        if let EditorTask::Work(errand) = task {
            let mut run = errand.begin();

            while run.go_on() {}

            if let Some(done) = run.finish() {
                self.took(done);
            }
        }
    }
}

impl EditorBlank {
    pub fn examples() -> [Self; 3] {
        [
            Self {
                title: "Nothing is open".to_owned(),
                words: "The menu of a file on the files page opens it here.".to_owned(),
                transfer: None,
                can_be_tried_again: false,
            },
            Self {
                title: "Opening tower.gcode".to_owned(),
                words: "It can be changed once all of it is here.".to_owned(),
                transfer: Some(ShownTransfer {
                    name: "tower.gcode".to_owned(),
                    words: "42 % of 104 MB, 8 s left".to_owned(),
                    fraction: Some(0.42),
                    tone: Tone::Quiet,
                    can_be_called_off: false,
                }),
                can_be_tried_again: false,
            },
            Self {
                title: "tower.gcode was not opened".to_owned(),
                words: "tower.gcode is not there anymore.".to_owned(),
                transfer: None,
                can_be_tried_again: true,
            },
        ]
    }
}

impl ShownSaving {
    pub fn examples() -> [Self; 4] {
        let shown = |words: &str, tone, fraction| Self {
            words: words.to_owned(),
            tone,
            fraction,
        };

        [
            shown(
                "Checking the whole text before it is saved…",
                Tone::Quiet,
                None,
            ),
            shown("Saving, 42 % of 104 MB", Tone::Quiet, Some(0.42)),
            shown("Saved.", Tone::Good, None),
            shown("Not saved. No space left on device", Tone::Danger, None),
        ]
    }
}
