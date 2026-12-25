use std::time::{SystemTime, UNIX_EPOCH};

use tiller_client::{
    Blank, ConsoleEntry, ConsoleFilter, ConsoleFilters, ConsoleInk, ConsoleKind, Day, Phase, Reason,
};

use super::{ShownConsoleSwitch, common::ShownBlank};
use crate::connection::View;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownConsole {
    pub lines: Vec<ShownLine>,
    pub refused: Option<String>,
    pub blank: Option<ShownBlank>,
    pub filters_title: String,
    pub filters: Vec<ShownConsoleSwitch>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLine {
    pub id: u64,
    pub at: SystemTime,
    pub time: String,
    pub kind: ShownKind,
    pub ink: ShownInk,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum ShownInk {
    Sent,
    Said,
    Quiet,
    Good,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum ShownKind {
    Command,
    Response,
    Error,
    Echo,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ConsoleMark {
    newest: Option<u64>,
    filters: ConsoleFilters,
    refused: Option<String>,
}

impl ShownConsole {
    pub(crate) fn of(view: &View, newest: u32) -> Self {
        let filters = view.wishes.console_filters;
        let most = usize::try_from(newest).unwrap_or(usize::MAX);

        let mut shown: Vec<_> = view
            .session
            .console()
            .entries()
            .rev()
            .filter(|entry| filters.show(entry))
            .take(most)
            .collect();

        shown.reverse();

        let today = Day::of(view.now, view.seconds_east());
        let blank = shown.is_empty().then(|| Blank::without_lines(view.session));

        Self {
            lines: shown
                .into_iter()
                .map(|entry| ShownLine::of(view, today, entry))
                .collect(),
            refused: refusal(view),
            blank: blank.map(|blank| ShownBlank::new(blank.title, blank.words, false)),
            filters_title: ConsoleFilter::TITLE.to_owned(),
            filters: ShownConsoleSwitch::all(filters),
        }
    }
}

impl ConsoleMark {
    pub fn of(view: &View) -> Self {
        let filters = view.wishes.console_filters;

        Self {
            newest: view
                .session
                .console()
                .entries()
                .rev()
                .find(|entry| filters.show(entry))
                .map(|entry| entry.serial),
            filters,
            refused: refusal(view),
        }
    }
}

impl ShownLine {
    fn of(view: &View, today: Day, entry: &ConsoleEntry) -> Self {
        Self {
            id: entry.serial,
            at: UNIX_EPOCH.checked_add(entry.at).unwrap_or(UNIX_EPOCH),
            time: entry.time(today, view.session.units().clock, view.seconds_east()),
            kind: entry.kind.into(),
            ink: entry.ink().into(),
            text: entry.text.clone(),
        }
    }
}

impl From<ConsoleKind> for ShownKind {
    fn from(kind: ConsoleKind) -> Self {
        match kind {
            ConsoleKind::Command => Self::Command,
            ConsoleKind::Response => Self::Response,
            ConsoleKind::Error => Self::Error,
            ConsoleKind::Echo => Self::Echo,
        }
    }
}

impl From<ConsoleInk> for ShownInk {
    fn from(ink: ConsoleInk) -> Self {
        match ink {
            ConsoleInk::Sent => Self::Sent,
            ConsoleInk::Said => Self::Said,
            ConsoleInk::Quiet => Self::Quiet,
            ConsoleInk::Good => Self::Good,
            ConsoleInk::Warning => Self::Warning,
            ConsoleInk::Danger => Self::Danger,
        }
    }
}

fn refusal(view: &View) -> Option<String> {
    (view.session.phase() == Phase::Offline).then(|| Reason::NotConnected.to_string())
}
