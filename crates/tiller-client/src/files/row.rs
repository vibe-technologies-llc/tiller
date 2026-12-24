use std::time::Duration;

use super::{FileColumn, FileItem, FileKind, FilePath};
use crate::{
    LookedUp, Outcome, Session, Tone, calendar::day_and_time, facts::millimetres, format,
    format::UNKNOWN,
};

const BETWEEN_FACTS: &str = " · ";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct FileRow {
    pub path: FilePath,
    pub name: String,
    pub folder: String,
    pub kind: FileKind,
    pub picture: Option<String>,
    pub cells: Vec<FileCell>,
    pub in_short: String,
    pub is_being_printed: bool,
    pub in_words: String,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct FileCell {
    pub column: FileColumn,
    pub text: String,
    pub outcome: Option<(&'static str, Tone)>,
}

impl FileRow {
    pub const BEING_PRINTED: &str = "Being printed";

    pub fn of(
        session: &Session,
        item: &FileItem,
        open: &FilePath,
        columns: &[FileColumn],
        pixels: u32,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let name = item.name().to_owned();
        let folder = item
            .path
            .beneath(open)
            .and_then(|rest| rest.rsplit_once('/'))
            .map_or_else(String::new, |(folder, _)| folder.to_owned());
        let is_being_printed = session.file_in_print().as_ref() == Some(&item.path);

        let cells: Vec<_> = columns
            .iter()
            .map(|column| FileCell::of(session, item, *column, now, &seconds_east))
            .collect();
        let known: Vec<_> = cells.iter().filter(|cell| cell.text != UNKNOWN).collect();

        let in_short = known
            .iter()
            .map(|cell| cell.text.as_str())
            .collect::<Vec<_>>()
            .join(BETWEEN_FACTS);

        let kind = if item.is_folder() { "Folder " } else { "" };
        let told = known
            .iter()
            .map(|cell| cell.in_words())
            .collect::<Vec<_>>()
            .join(", ");
        let printing = if is_being_printed {
            format!(". {}", Self::BEING_PRINTED)
        } else {
            String::new()
        };
        let place = if folder.is_empty() {
            String::new()
        } else {
            format!(", in {folder}")
        };

        Self {
            in_words: format!("{kind}{name}{place}{printing}. {told}"),
            path: item.path.clone(),
            kind: item.kind,
            picture: item.picture(pixels),
            name,
            folder,
            cells,
            in_short,
            is_being_printed,
        }
    }
}

impl FileCell {
    fn of(
        session: &Session,
        item: &FileItem,
        column: FileColumn,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let details = item.details.as_deref();
        let units = session.units();
        let when = |moment| day_and_time(moment, now, units.clock, &seconds_east);

        let text = match column {
            FileColumn::Modified => item.modified.map(when),
            FileColumn::Size => item.size.map(format::size),
            FileColumn::Time => item.estimated().map(format::duration),

            FileColumn::Weight => {
                details.and_then(|details| details.filament_weight_total.map(format::weight))
            }

            FileColumn::Filament => {
                details.and_then(|details| details.filament_total.map(format::length))
            }

            FileColumn::LayerHeight => {
                details.and_then(|details| details.layer_height.map(millimetres))
            }

            FileColumn::LastPrinted => item.last_printed().map(when),
        };
        let outcome = (column == FileColumn::LastPrinted)
            .then(|| last_outcome(session, item))
            .flatten()
            .map(|outcome| (outcome.words(), outcome.tone()));

        Self {
            column,
            text: text.unwrap_or_else(|| UNKNOWN.to_owned()),
            outcome,
        }
    }

    fn in_words(&self) -> String {
        let label = self.column.label().to_lowercase();

        match self.outcome {
            Some((outcome, _)) => {
                format!("{label} {}, {}", self.text, outcome.to_lowercase())
            }

            None => format!("{label} {}", self.text),
        }
    }
}

pub(super) fn last_outcome(session: &Session, item: &FileItem) -> Option<Outcome> {
    let id = item.details.as_ref()?.job_id.as_deref()?;

    match session.prints().print(id) {
        LookedUp::Found(print) => Some(print.outcome),
        LookedUp::Reading | LookedUp::Missing => None,
    }
}
