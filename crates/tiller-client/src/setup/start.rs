use std::sync::Arc;

use tiller_protocol::calls::macros::{LineChange, StartMacro};

use super::ShownLine;
use crate::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartLines {
    pub title: String,
    pub words: String,
    pub lines: Arc<[ShownLine]>,
    pub copied: Option<Copied>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub label: &'static str,
    pub about: &'static str,
    pub text: String,
}

impl StartLines {
    pub const COPIED: &str = "Copied";
    pub const NOT_COPIED: &str = "It could not be copied. Mark the lines and copy them by hand.";

    pub fn label(&self) -> String {
        format!("Lines of {}", self.title)
    }

    pub fn of(session: &Session) -> Option<Self> {
        let start = &session.setup().shown()?.start_macro;

        (!start.name.is_empty()).then(|| Self {
            title: match &start.path {
                Some(path) => format!("{} in {path}", start.name),
                None => start.name.clone(),
            },
            words: start.words.clone(),
            lines: ShownLine::all(&start.lines),
            copied: copied_from(start),
        })
    }
}

fn copied_from(start: &StartMacro) -> Option<Copied> {
    if start.lines.is_empty() {
        return None;
    }

    let mut text = start
        .lines
        .iter()
        .filter(|line| line.change != LineChange::Removed)
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    text.push('\n');

    let about = if start.is_there {
        "Copies all of it as it should read, from gcode: to its last line. Put it in place of what \
         is there."
    } else {
        "Copies the whole macro. Change what your printer needs otherwise."
    };

    Some(Copied {
        label: "Copy the lines",
        about,
        text,
    })
}
