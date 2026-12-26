mod entry;
mod filters;
mod reader;

use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use tiller_protocol::calls::server::StoredGcode;

use self::entry::Line;
pub use self::{
    entry::{ConsoleEntry, ConsoleInk, ConsoleKind},
    filters::{ConsoleFilter, ConsoleFilters},
    reader::Reader,
};

const TYPED_LINES_KEPT: usize = 200;
const ENOUGH_TO_RECOGNISE: usize = 20;
const CLOCKS_DIFFER_AT_MOST: Duration = Duration::from_mins(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    Typed,
    Pressed,
}

#[derive(Clone, Debug)]
pub struct Console {
    entries: VecDeque<ConsoleEntry>,
    capacity: usize,
    next_serial: u64,
    store_asked_at: u64,
    typed: VecDeque<String>,
    has_read_a_store: bool,
    told_before_klipper: Option<String>,
}

impl Console {
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &ConsoleEntry> + ExactSizeIterator {
        self.entries.iter()
    }

    pub fn entry(&self, serial: u64) -> Option<&ConsoleEntry> {
        let at = self
            .entries
            .binary_search_by_key(&serial, |entry| entry.serial)
            .ok()?;

        self.entries.get(at)
    }

    pub fn after(&self, serial: Option<u64>) -> impl Iterator<Item = &ConsoleEntry> {
        let known = serial.map_or(0, |serial| {
            self.entries.partition_point(|entry| entry.serial <= serial)
        });

        self.entries.iter().skip(known)
    }

    pub fn oldest(&self) -> Option<u64> {
        self.entries.front().map(|entry| entry.serial)
    }

    pub fn typed(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.typed.iter().map(String::as_str)
    }

    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity,
            next_serial: 0,
            store_asked_at: 0,
            typed: VecDeque::new(),
            has_read_a_store: false,
            told_before_klipper: None,
        }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.capacity
    }

    pub(crate) fn command(&mut self, at: Duration, text: &str, origin: Origin) -> u64 {
        if origin == Origin::Typed {
            self.remember(text);
        }

        self.push(Line {
            at,
            kind: ConsoleKind::Command,
            text: text.to_owned(),
            is_pressed: origin == Origin::Pressed,
            is_our_own_word: false,
        })
    }

    pub(crate) fn response(&mut self, at: Duration, message: &str) {
        let line = Line::heard(at, message);
        let told_before = self.told_before_klipper.take();

        if line.kind == ConsoleKind::Error && told_before.as_deref() == Some(first_line(&line.text))
        {
            return;
        }

        self.push(line);
    }

    pub(crate) fn went_wrong(&mut self, at: Duration, command: u64, words: &str) {
        let is_told = self
            .after(Some(command))
            .any(|entry| entry.is_an_error() && first_line(&entry.text) == first_line(words));

        if is_told {
            return;
        }

        self.told_before_klipper = Some(first_line(words).to_owned());
        self.push(Line {
            at,
            kind: ConsoleKind::Error,
            text: words.trim().to_owned(),
            is_pressed: false,
            is_our_own_word: true,
        });
    }

    pub(crate) fn store_asked(&mut self) {
        self.store_asked_at = self.next_serial;
    }

    pub(crate) fn seed(&mut self, stored: Vec<StoredGcode>) {
        let mut stored: Vec<_> = stored.into_iter().filter_map(Line::stored).collect();

        know_presses_again(&self.entries, &mut stored);

        if !self.has_read_a_store {
            self.learn_what_was_typed(&stored);
        }

        let (sent_since, known): (Vec<_>, Vec<_>) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| {
                entry.kind == ConsoleKind::Command && entry.serial >= self.store_asked_at
            });

        if let Some(already_known) = how_many_are_known(&known, &stored) {
            let missed = missed(&known, stored, already_known);

            self.entries = known.into();
            self.push_all(missed);
        } else {
            let our_own_words = known.into_iter().filter(|entry| entry.is_our_own_word);

            self.push_all(stored);
            self.push_all(our_own_words.map(Line::from));
        }

        self.push_all(sent_since.into_iter().map(Line::from));
    }

    fn learn_what_was_typed(&mut self, stored: &[Line]) {
        let since = std::mem::take(&mut self.typed);
        let before = stored
            .iter()
            .filter(|line| line.kind == ConsoleKind::Command && !line.is_pressed)
            .map(|line| line.text.clone());

        for text in before.chain(since) {
            self.remember(&text);
        }

        self.has_read_a_store = true;
    }

    fn remember(&mut self, text: &str) {
        if text.trim().is_empty() || self.typed.back().is_some_and(|last| last == text) {
            return;
        }

        self.typed.push_back(text.to_owned());

        while self.typed.len() > TYPED_LINES_KEPT {
            self.typed.pop_front();
        }
    }

    fn push_all(&mut self, lines: impl IntoIterator<Item = Line>) {
        for line in lines {
            self.push(line);
        }
    }

    fn push(&mut self, line: Line) -> u64 {
        let serial = self.next_serial;

        self.next_serial += 1;
        self.entries.push_back(line.numbered(serial));

        while self.entries.len() > self.capacity {
            self.entries.pop_front();
        }

        serial
    }
}

fn first_line(text: &str) -> &str {
    text.trim().lines().next().unwrap_or_default().trim()
}

fn know_presses_again(known: &VecDeque<ConsoleEntry>, stored: &mut [Line]) {
    let mut pairs: Vec<_> = known
        .iter()
        .filter(|entry| entry.kind == ConsoleKind::Command)
        .flat_map(|entry| {
            stored
                .iter()
                .enumerate()
                .filter(|(_, line)| is_the_same(line, entry))
                .map(|(at, line)| {
                    (
                        line.at.abs_diff(entry.at),
                        entry.serial,
                        at,
                        entry.is_pressed,
                    )
                })
        })
        .collect();

    pairs.sort_unstable();

    let mut matched_entries = HashSet::new();
    let mut matched_lines = HashSet::new();

    for (_, serial, at, is_pressed) in pairs {
        if matched_entries.contains(&serial) || matched_lines.contains(&at) {
            continue;
        }

        matched_entries.insert(serial);
        matched_lines.insert(at);
        stored[at].is_pressed |= is_pressed;
    }
}

fn how_many_are_known(known: &[ConsoleEntry], stored: &[Line]) -> Option<usize> {
    let heard: Vec<_> = known
        .iter()
        .rev()
        .filter(|entry| entry.kind != ConsoleKind::Command && !entry.is_our_own_word)
        .take(ENOUGH_TO_RECOGNISE)
        .collect();

    if heard.is_empty() {
        return None;
    }

    let answers: Vec<_> = stored
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, line)| line.kind != ConsoleKind::Command)
        .collect();

    answers
        .windows(heard.len())
        .find(|candidate| {
            candidate
                .iter()
                .zip(&heard)
                .all(|((_, line), entry)| is_the_same(line, entry))
        })
        .map(|candidate| candidate[0].0 + 1)
}

fn is_the_same(line: &Line, entry: &ConsoleEntry) -> bool {
    line.kind == entry.kind
        && line.text == entry.text
        && line.at.abs_diff(entry.at) <= CLOCKS_DIFFER_AT_MOST
}

fn missed(known: &[ConsoleEntry], stored: Vec<Line>, already_known: usize) -> Vec<Line> {
    let mut sent_last: Vec<_> = known
        .iter()
        .rev()
        .take_while(|entry| entry.kind == ConsoleKind::Command || entry.is_our_own_word)
        .filter(|entry| entry.kind == ConsoleKind::Command)
        .map(|entry| entry.text.as_str())
        .collect();

    stored
        .into_iter()
        .skip(already_known)
        .filter(|line| {
            let known_at = sent_last
                .iter()
                .rposition(|sent| line.kind == ConsoleKind::Command && *sent == line.text);

            known_at.map(|at| sent_last.remove(at)).is_none()
        })
        .collect()
}

#[cfg(test)]
mod tests;
