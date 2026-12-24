use std::time::Duration;

use crate::{Clock, Console, ConsoleEntry, ConsoleKind, calendar::day_and_time};

const SAID_WHEN_IT_PAUSES: &str = "Job queue paused: ";
const STARTS_A_PRINT: &str = "SDCARD_PRINT_FILE";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Halted {
    at: Duration,
    why: String,
}

impl Halted {
    pub fn told_in(entry: &ConsoleEntry) -> Option<Self> {
        let why = entry
            .text
            .strip_prefix(SAID_WHEN_IT_PAUSES)
            .filter(|_| entry.kind == ConsoleKind::Response)?;

        Some(Self {
            at: entry.at,
            why: why.split_whitespace().collect::<Vec<_>>().join(" "),
        })
    }

    pub fn last_told_in(console: &Console) -> Option<Self> {
        console
            .entries()
            .rev()
            .take_while(|entry| {
                entry.kind != ConsoleKind::Command || !entry.text.starts_with(STARTS_A_PRINT)
            })
            .find_map(Self::told_in)
    }

    pub fn in_words(
        &self,
        now: Duration,
        clock: Clock,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> String {
        format!(
            "{}: {}.",
            day_and_time(self.at, now, clock, seconds_east),
            self.why.trim_end_matches('.')
        )
    }
}
