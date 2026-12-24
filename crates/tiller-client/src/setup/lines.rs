use std::sync::Arc;

use tiller_protocol::calls::macros::{ChangedLine, LineChange, PlannedChange};

use crate::{Session, format::counted};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Kept,
    Added,
    Removed,
    LeftOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownLine {
    pub kind: LineKind,
    pub number: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownChange {
    pub path: String,
    pub summary: String,
    pub lines: Arc<[ShownLine]>,
}

impl LineKind {
    pub fn sign(self) -> &'static str {
        match self {
            Self::Kept => "",
            Self::Added => "+",
            Self::Removed => "−",
            Self::LeftOut => "…",
        }
    }

    pub fn in_words(self) -> &'static str {
        match self {
            Self::Kept => "Stays",
            Self::Added => "Added",
            Self::Removed => "Removed",
            Self::LeftOut => "Lines that stay are left out here",
        }
    }
}

impl ShownLine {
    pub fn in_words(&self) -> String {
        let Self { kind, number, text } = self;

        match kind {
            LineKind::LeftOut => kind.in_words().to_owned(),
            _ if text.trim().is_empty() => format!("{}, line {number}, empty", kind.in_words()),
            _ => format!("{}, line {number}: {}", kind.in_words(), text.trim()),
        }
    }

    pub fn examples() -> Arc<[Self]> {
        let line = |change, number, text: &str| ChangedLine {
            change,
            number,
            text: text.to_owned(),
        };

        Self::all(&[
            line(LineChange::Kept, 41, "[gcode_macro PRINT_START]"),
            line(LineChange::Kept, 42, "gcode:"),
            line(LineChange::Removed, 43, "  LINE_PURGE"),
            line(LineChange::Added, 43, "  TILLER_PURGE"),
            line(LineChange::Added, 44, ""),
            line(
                LineChange::Kept,
                112,
                "path: ~/printer_data/a_folder_with_a_long_name/another_one/and_the_gcodes_in_it",
            ),
        ])
    }

    pub(super) fn all(lines: &[ChangedLine]) -> Arc<[Self]> {
        let mut shown = Vec::with_capacity(lines.len());
        let mut next = None;

        for line in lines {
            let kind = match line.change {
                LineChange::Kept => LineKind::Kept,
                LineChange::Added => LineKind::Added,
                LineChange::Removed => LineKind::Removed,
            };
            let leaves_some_out =
                kind == LineKind::Kept && next.is_some_and(|next| next != line.number);

            if leaves_some_out {
                shown.push(Self {
                    kind: LineKind::LeftOut,
                    number: String::new(),
                    text: String::new(),
                });
            }

            if kind != LineKind::Removed {
                next = Some(line.number + 1);
            }

            shown.push(Self {
                kind,
                number: line.number.to_string(),
                text: line.text.replace('\t', "    "),
            });
        }

        shown.into()
    }
}

impl ShownChange {
    pub const NOTHING: &str = "Tick a step, and each line it changes is shown here.";

    pub fn label_of(path: &str) -> String {
        format!("Lines that change in {path}")
    }

    pub fn all(session: &Session) -> Vec<Self> {
        session
            .setup()
            .shown()
            .map_or_default(|shown| shown.changes.iter().map(Self::of).collect())
    }

    fn of(change: &PlannedChange) -> Self {
        let of_kind = |kind| {
            change
                .lines
                .iter()
                .filter(|line| line.change == kind)
                .count()
        };
        let (added, removed) = (of_kind(LineChange::Added), of_kind(LineChange::Removed));

        let summary = match (change.is_new, added, removed) {
            (true, added, _) => format!("A new file, {}", counted(added, "line")),
            (false, added, 0) => format!("{} added", counted(added, "line")),
            (false, 0, removed) => format!("{} removed", counted(removed, "line")),

            (false, added, removed) => {
                format!("{} added, {removed} removed", counted(added, "line"))
            }
        };

        Self {
            path: change.path.clone(),
            summary,
            lines: ShownLine::all(&change.lines),
        }
    }
}
