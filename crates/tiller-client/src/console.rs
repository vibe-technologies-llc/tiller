use std::{collections::VecDeque, time::Duration};

use tiller_protocol::calls::server::{GcodeOrigin, StoredGcode};

const ERROR_PREFIX: &str = "!!";
const ECHO_PREFIX: &str = "//";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ConsoleKind {
    Command,
    Response,
    Error,
    Echo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleEntry {
    pub serial: u64,
    pub at: Duration,
    pub kind: ConsoleKind,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Console {
    entries: VecDeque<ConsoleEntry>,
    capacity: usize,
    next_serial: u64,
    store_asked_at: u64,
}

impl Console {
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &ConsoleEntry> + ExactSizeIterator {
        self.entries.iter()
    }

    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity,
            next_serial: 0,
            store_asked_at: 0,
        }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.capacity
    }

    pub(crate) fn command(&mut self, at: Duration, text: &str) {
        self.push(at, ConsoleKind::Command, text.to_owned());
    }

    pub(crate) fn response(&mut self, at: Duration, message: &str) {
        let (kind, text) = told(message);

        self.push(at, kind, text);
    }

    pub(crate) fn store_asked(&mut self) {
        self.store_asked_at = self.next_serial;
    }

    pub(crate) fn seed(&mut self, stored: Vec<StoredGcode>) {
        let known = std::mem::take(&mut self.entries);
        let sent_since = known.into_iter().filter(|entry| {
            entry.kind == ConsoleKind::Command && entry.serial >= self.store_asked_at
        });
        let sent_since: Vec<_> = sent_since.collect();

        for entry in stored {
            let at = Duration::try_from_secs_f64(entry.time).unwrap_or_default();

            match entry.origin {
                GcodeOrigin::Command => self.command(at, &entry.message),
                GcodeOrigin::Response => self.response(at, &entry.message),
            }
        }

        for entry in sent_since {
            self.push(entry.at, entry.kind, entry.text);
        }
    }

    fn push(&mut self, at: Duration, kind: ConsoleKind, text: String) {
        self.entries.push_back(ConsoleEntry {
            serial: self.next_serial,
            at,
            kind,
            text,
        });
        self.next_serial += 1;

        while self.entries.len() > self.capacity {
            self.entries.pop_front();
        }
    }
}

fn told(message: &str) -> (ConsoleKind, String) {
    let marked = [
        (ERROR_PREFIX, ConsoleKind::Error),
        (ECHO_PREFIX, ConsoleKind::Echo),
    ];

    for (prefix, kind) in marked {
        if message.starts_with(prefix) {
            return (kind, without_prefix(message, prefix));
        }
    }

    (ConsoleKind::Response, message.to_owned())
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

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: Duration = Duration::from_hours(12);

    fn shown(console: &Console) -> Vec<(ConsoleKind, &str)> {
        console
            .entries()
            .map(|entry| (entry.kind, entry.text.as_str()))
            .collect()
    }

    fn stored(message: &str, origin: GcodeOrigin) -> StoredGcode {
        StoredGcode {
            message: message.to_owned(),
            time: 10.0,
            origin,
        }
    }

    #[test]
    fn what_klipper_answers_is_told_apart_by_how_it_starts() {
        let mut console = Console::new(10);

        console.command(NOON, "G28");
        console.response(NOON, "!! Must home axis first");
        console.response(NOON, "// probe at 1,2\n// is z=0.1");
        console.response(NOON, "ok T:20.0");

        assert_eq!(
            shown(&console),
            [
                (ConsoleKind::Command, "G28"),
                (ConsoleKind::Error, "Must home axis first"),
                (ConsoleKind::Echo, "probe at 1,2\nis z=0.1"),
                (ConsoleKind::Response, "ok T:20.0"),
            ]
        );
    }

    #[test]
    fn the_oldest_entries_make_room() {
        let mut console = Console::new(2);

        for command in ["G1", "G2", "G3"] {
            console.command(NOON, command);
        }

        assert_eq!(
            shown(&console),
            [(ConsoleKind::Command, "G2"), (ConsoleKind::Command, "G3")]
        );
    }

    #[test]
    fn a_command_sent_while_the_store_was_on_its_way_stays() {
        let mut console = Console::new(10);

        console.command(NOON, "M84");
        console.store_asked();
        console.command(NOON, "G28");
        console.seed(vec![
            stored("M84", GcodeOrigin::Command),
            stored("// off", GcodeOrigin::Response),
        ]);

        let serials: Vec<_> = console.entries().map(|entry| entry.serial).collect();

        assert_eq!(
            shown(&console),
            [
                (ConsoleKind::Command, "M84"),
                (ConsoleKind::Echo, "off"),
                (ConsoleKind::Command, "G28"),
            ]
        );
        assert_eq!(serials, [2, 3, 4]);
    }
}
