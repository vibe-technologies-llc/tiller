use std::time::{SystemTime, UNIX_EPOCH};

use tiller_client::{ConsoleEntry, ConsoleKind, Phase, Reason};

use crate::connection::View;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownConsole {
    pub lines: Vec<ShownLine>,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLine {
    pub id: u64,
    pub at: SystemTime,
    pub kind: ShownKind,
    pub text: String,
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
    refused: Option<String>,
}

impl ShownConsole {
    pub(crate) fn of(view: &View, newest: u32) -> Self {
        let entries = view.session.console().entries();
        let most = usize::try_from(newest).unwrap_or(usize::MAX);

        let older = entries.len().saturating_sub(most);

        Self {
            lines: entries.skip(older).map(Into::into).collect(),
            refused: refusal(view),
        }
    }
}

impl ConsoleMark {
    pub fn of(view: &View) -> Self {
        Self {
            newest: view
                .session
                .console()
                .entries()
                .next_back()
                .map(|entry| entry.serial),
            refused: refusal(view),
        }
    }
}

impl From<&ConsoleEntry> for ShownLine {
    fn from(entry: &ConsoleEntry) -> Self {
        Self {
            id: entry.serial,
            at: UNIX_EPOCH.checked_add(entry.at).unwrap_or(UNIX_EPOCH),
            kind: entry.kind.into(),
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

fn refusal(view: &View) -> Option<String> {
    (view.session.phase() == Phase::Offline).then(|| Reason::NotConnected.to_string())
}
