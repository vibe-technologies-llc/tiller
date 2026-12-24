use std::time::Duration;

use crate::{FileItem, FilePath, Session, calendar, format, natural};

const FOLDER: &str = "logs";
const BEING_WRITTEN: &str = ".log";
const MOST_SHOWN: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logs {
    pub rows: Vec<LogRow>,
    pub older: Option<String>,
    pub free: Option<String>,
    pub blank: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogRow {
    pub path: FilePath,
    pub name: String,
    pub size: String,
    pub changed: String,
}

impl Logs {
    pub const TITLE: &str = "Logs";

    pub fn folder() -> Option<FilePath> {
        FilePath::parse(FOLDER)
    }

    pub fn of(session: &Session, seconds_east: impl Fn(Duration) -> i32) -> Option<Self> {
        let files = session.files();
        let folder = Self::folder()?;
        let clock = session.units().clock;

        if files.is_absent() {
            return None;
        }

        if let Some(problem) = files.problem().or_else(|| files.problem_in(&folder)) {
            return Some(Self {
                rows: Vec::new(),
                older: None,
                free: None,
                blank: Some(problem.to_owned()),
            });
        }

        if !files.is_known(&folder) {
            return None;
        }

        let mut logs: Vec<_> = files
            .items_in(&folder)
            .filter(|item| !item.is_folder() && !item.path.is_hidden())
            .collect();

        logs.sort_by(|one, other| {
            is_old(one)
                .cmp(&is_old(other))
                .then_with(|| natural::by_name(one.name(), other.name()))
        });

        let older = logs
            .len()
            .checked_sub(MOST_SHOWN)
            .filter(|count| *count > 0)
            .map(|count| format!("{} more among the files", format::counted(count, "log")));

        Some(Self {
            blank: logs
                .is_empty()
                .then(|| "No log has been written yet.".to_owned()),
            rows: logs
                .into_iter()
                .take(MOST_SHOWN)
                .map(|item| LogRow {
                    path: item.path.clone(),
                    name: item.name().to_owned(),
                    size: item
                        .size
                        .map_or_else(|| format::UNKNOWN.to_owned(), format::size),
                    changed: item.modified.map_or_default(|modified| {
                        calendar::day_and_time(modified, session.now(), clock, &seconds_east)
                    }),
                })
                .collect(),
            older,
            free: files
                .free_space()
                .map(|free| format!("{} are free on its disk", format::size(free))),
        })
    }
}

fn is_old(item: &FileItem) -> bool {
    !item.name().ends_with(BEING_WRITTEN)
}
