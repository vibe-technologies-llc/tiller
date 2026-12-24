use std::{collections::VecDeque, time::Duration};

const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub serial: u64,
    pub at: Duration,
    pub client: String,
    pub printer: Option<String>,
    pub asked: String,
    pub outcome: Option<String>,
}

#[derive(Default)]
pub struct Record {
    entries: VecDeque<Entry>,
    next_serial: u64,
}

impl Record {
    pub fn begin(&mut self, at: Duration, client: String, asked: String) -> u64 {
        let serial = self.next_serial;

        self.next_serial += 1;
        self.entries.push_front(Entry {
            serial,
            at,
            client,
            printer: None,
            asked,
            outcome: None,
        });
        self.entries.truncate(MOST);
        serial
    }

    pub fn name(&mut self, serial: u64, asked: String) {
        if let Some(entry) = self.entry(serial) {
            entry.asked = asked;
        }
    }

    pub fn is_about(&mut self, serial: u64, printer: String) {
        if let Some(entry) = self.entry(serial) {
            entry.printer = Some(printer);
        }
    }

    pub fn end(&mut self, serial: u64, outcome: String) {
        if let Some(entry) = self.entry(serial) {
            entry.outcome = Some(outcome);
        }
    }

    fn entry(&mut self, serial: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.serial == serial)
    }

    pub fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_keeps_the_newest_and_what_came_of_them() {
        let mut record = Record::default();

        for number in 0..=MOST {
            record.begin(Duration::ZERO, "A client".to_owned(), number.to_string());
        }

        record.end(0, "forgotten".to_owned());
        record.end(MOST as u64, "allowed".to_owned());

        let kept: Vec<_> = record.newest_first().collect();

        assert_eq!(kept.len(), MOST);
        assert_eq!(kept[0].outcome.as_deref(), Some("allowed"));
        assert_eq!(kept[MOST - 1].asked, "1");
    }
}
