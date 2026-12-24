use std::time::Duration;

use tiller_protocol::calls::server::{GcodeOrigin, StoredGcode};

use crate::{Clock, Day, action::script, format};

const ERROR_PREFIX: &str = "!!";
const ANSWER_PREFIX: &str = "//";
const ECHO_PREFIX: &str = "echo:";
const ACKNOWLEDGED: &str = "ok";
const NO_HEATER_REPORTED: &str = "T:0";
const ASKS_FOR_TEMPERATURES: &str = "M105";
const UNKNOWN_COMMAND: &str = "Unknown command:";
const STATE_OF_KLIPPER: &str = "Klipper state:";
const READY: &str = "Ready";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ConsoleKind {
    Command,
    Response,
    Error,
    Echo,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ConsoleInk {
    Sent,
    Said,
    Quiet,
    Good,
    Warning,
    Danger,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleEntry {
    pub serial: u64,
    pub at: Duration,
    pub kind: ConsoleKind,
    pub text: String,
    pub is_pressed: bool,
    pub(super) is_our_own_word: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at: Duration,
    pub kind: ConsoleKind,
    pub text: String,
    pub is_pressed: bool,
    pub is_our_own_word: bool,
}

impl ConsoleKind {
    pub fn mark(self) -> &'static str {
        match self {
            Self::Command => ">",
            Self::Error => "!!",
            Self::Response | Self::Echo => "",
        }
    }

    pub fn spoken(self) -> &'static str {
        match self {
            Self::Command => "Sent",
            Self::Error => "Error",
            Self::Response | Self::Echo => "",
        }
    }
}

impl ConsoleEntry {
    pub fn example(serial: u64, at: Duration, said: &str) -> Self {
        let line = match said.strip_prefix(Self::EXAMPLE_OF_A_COMMAND) {
            Some(command) => Line {
                kind: ConsoleKind::Command,
                ..Line::heard(at, command)
            },
            None => Line::heard(at, said),
        };

        line.numbered(serial)
    }

    pub const EXAMPLE_OF_A_COMMAND: &str = "> ";
    pub const EXAMPLES: [&str; 9] = [
        "// Klipper state: Ready",
        "> G28",
        "> M105",
        "B:60.0 /60.0 T0:214.9 /215.0",
        "> BED_MESH_CALIBRATE ADAPTIVE=1",
        "// Generating new points...\n// Adapted mesh bounds: (20.0, 20.0), (180.0, 180.0)",
        "echo: purging",
        "// Unknown command:\"LOAD\"",
        "!! Must home axis first: 260.000 10.000 5.000 [0.000]",
    ];

    pub fn ink(&self) -> ConsoleInk {
        match self.kind {
            ConsoleKind::Command => ConsoleInk::Sent,
            ConsoleKind::Error => ConsoleInk::Danger,
            ConsoleKind::Echo => ConsoleInk::Said,
            ConsoleKind::Response if self.is_about_temperatures() => ConsoleInk::Quiet,
            ConsoleKind::Response if self.text.starts_with(UNKNOWN_COMMAND) => ConsoleInk::Warning,

            ConsoleKind::Response => match self.text.strip_prefix(STATE_OF_KLIPPER) {
                Some(state) if state.trim() == READY => ConsoleInk::Good,
                Some(_) => ConsoleInk::Warning,
                None => ConsoleInk::Said,
            },
        }
    }

    pub fn time(&self, today: Day, clock: Clock, seconds_east: impl Fn(Duration) -> i32) -> String {
        format::time_in_a_log(self.at, today, clock, seconds_east)
    }

    pub fn is_an_error(&self) -> bool {
        self.kind == ConsoleKind::Error
    }

    pub fn is_about_temperatures(&self) -> bool {
        match self.kind {
            ConsoleKind::Command => self.text.trim() == ASKS_FOR_TEMPERATURES,
            ConsoleKind::Response => is_a_temperature_report(&self.text),
            ConsoleKind::Error | ConsoleKind::Echo => false,
        }
    }
}

impl Line {
    pub fn heard(at: Duration, message: &str) -> Self {
        let (kind, text) = told(message);

        Self {
            at,
            kind,
            text,
            is_pressed: false,
            is_our_own_word: false,
        }
    }

    pub fn stored(stored: StoredGcode) -> Option<Self> {
        let at = Duration::try_from_secs_f64(stored.time).unwrap_or_default();

        match stored.origin {
            GcodeOrigin::Command if stored.message == script::put_back() => None,

            GcodeOrigin::Command => Some(Self {
                at,
                kind: ConsoleKind::Command,
                is_pressed: script::is_a_move_of_ours(&stored.message),
                text: stored.message,
                is_our_own_word: false,
            }),

            GcodeOrigin::Response => Some(Self::heard(at, &stored.message)),
        }
    }

    pub fn numbered(self, serial: u64) -> ConsoleEntry {
        ConsoleEntry {
            serial,
            at: self.at,
            kind: self.kind,
            text: self.text,
            is_pressed: self.is_pressed,
            is_our_own_word: self.is_our_own_word,
        }
    }
}

impl From<ConsoleEntry> for Line {
    fn from(entry: ConsoleEntry) -> Self {
        Self {
            at: entry.at,
            kind: entry.kind,
            text: entry.text,
            is_pressed: entry.is_pressed,
            is_our_own_word: entry.is_our_own_word,
        }
    }
}

fn told(message: &str) -> (ConsoleKind, String) {
    let marked = [
        (ERROR_PREFIX, ConsoleKind::Error),
        (ANSWER_PREFIX, ConsoleKind::Response),
    ];

    for (prefix, kind) in marked {
        if message.starts_with(prefix) {
            return (kind, without_prefix(message, prefix));
        }
    }

    let kind = if message.starts_with(ECHO_PREFIX) {
        ConsoleKind::Echo
    } else {
        ConsoleKind::Response
    };

    (kind, message.to_owned())
}

fn without_prefix(message: &str, prefix: &str) -> String {
    let lines: Vec<_> = message
        .lines()
        .map(|line| {
            line.strip_prefix(prefix)
                .map_or(line, |rest| rest.strip_prefix(' ').unwrap_or(rest))
        })
        .collect();

    lines.join("\n")
}

fn is_a_temperature_report(text: &str) -> bool {
    let report = text.strip_prefix(ACKNOWLEDGED).unwrap_or(text).trim();
    let is_a_number = |text: &str| text.parse::<f64>().is_ok();
    let is_a_reading = |word: &str| {
        word.split_once(':')
            .is_some_and(|(name, value)| !name.is_empty() && is_a_number(value))
    };

    let mut words = report.split_whitespace();
    let mut has_a_target = false;
    let starts_with_a_reading = words.next().is_some_and(is_a_reading);

    let goes_on_like_that = words.all(|word| match word.strip_prefix('/') {
        Some(target) => {
            has_a_target = true;
            is_a_number(target)
        }

        None => is_a_reading(word),
    });

    starts_with_a_reading && goes_on_like_that && (has_a_target || report == NO_HEATER_REPORTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: Duration = Duration::from_hours(12);

    fn heard(message: &str) -> ConsoleEntry {
        Line::heard(NOON, message).numbered(0)
    }

    #[test]
    fn a_report_of_temperatures_is_told_from_everything_that_looks_like_one() {
        for report in [
            "ok T:20.0 /0.0 B:21.4 /60.0",
            "B:60.0 /60.0 T0:214.9 /215.0",
            "T:0",
        ] {
            assert!(heard(report).is_about_temperatures(), "{report}");
        }

        for other in [
            "X:0.000 Y:10.000 Z:5.000 E:0.000",
            "// probe at 1.0,2.0 is z=0.1",
            "echo: T:20.0 /0.0",
            "ok",
            "",
        ] {
            assert!(!heard(other).is_about_temperatures(), "{other}");
        }
    }

    #[test]
    fn colours_go_by_what_a_line_means() {
        for (message, ink) in [
            ("!! Must home axis first", ConsoleInk::Danger),
            ("// Unknown command:\"M900\"", ConsoleInk::Warning),
            ("// Klipper state: Ready", ConsoleInk::Good),
            ("// Klipper state: Shutdown", ConsoleInk::Warning),
            ("T:20.0 /0.0", ConsoleInk::Quiet),
            ("echo: purging", ConsoleInk::Said),
        ] {
            assert_eq!(heard(message).ink(), ink, "{message}");
        }
    }
}
