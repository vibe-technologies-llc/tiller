use std::collections::VecDeque;

use tokio::time::Instant;

use crate::print::recorder::{Entry, Step};

const MOST: usize = 256;

#[derive(Debug, Default)]
pub struct Owed {
    entries: VecDeque<Entry>,
    not_before: Option<Instant>,
}

impl Owed {
    pub fn add(&mut self, entry: Entry) {
        if entry.step == Step::GoesOn && !self.entries.is_empty() {
            return;
        }

        if self.entries.len() == MOST {
            let forgotten = self.entries.pop_front();

            tracing::warn!(
                file = forgotten.map(|entry| entry.job.file),
                "too much of the history waits to be written, the oldest is forgotten"
            );
        }

        self.entries.push_back(entry);
    }

    pub fn next(&mut self, now: Instant) -> Option<Entry> {
        if self.not_before.is_some_and(|moment| now < moment) {
            return None;
        }

        self.not_before = None;
        self.entries.pop_front()
    }

    pub fn put_back(&mut self, entry: Entry, not_before: Instant) {
        if entry.step == Step::GoesOn {
            return;
        }

        self.entries.push_front(entry);
        self.not_before = Some(not_before);
    }

    pub fn due_at(&self) -> Option<Instant> {
        self.not_before
    }
}
