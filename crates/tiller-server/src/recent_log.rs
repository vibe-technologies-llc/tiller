use std::{
    collections::VecDeque,
    io::{self, Write},
    sync::Arc,
};

use parking_lot::Mutex;
use tracing_subscriber::fmt::MakeWriter;

const MOST_BYTES: usize = 1024 * 1024;
const LONGEST_ENTRY: usize = 16 * 1024;

#[derive(Debug, Default)]
struct Entries {
    kept: VecDeque<Box<[u8]>>,
    bytes: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RecentLog(Arc<Mutex<Entries>>);

impl RecentLog {
    pub fn text(&self) -> Option<Vec<u8>> {
        let entries = self.0.lock();

        (entries.bytes > 0).then(|| {
            entries
                .kept
                .iter()
                .flat_map(|entry| &**entry)
                .copied()
                .collect()
        })
    }

    fn keep(&self, entry: &[u8]) {
        let entry = match entry.get(..LONGEST_ENTRY - 1) {
            Some(beginning) => [beginning, b"\n"].concat().into_boxed_slice(),
            None => entry.into(),
        };

        let mut entries = self.0.lock();

        entries.bytes += entry.len();
        entries.kept.push_back(entry);

        while entries.bytes > MOST_BYTES
            && let Some(oldest) = entries.kept.pop_front()
        {
            entries.bytes -= oldest.len();
        }
    }
}

impl Write for RecentLog {
    fn write(&mut self, entry: &[u8]) -> io::Result<usize> {
        self.keep(entry);

        Ok(entry.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for RecentLog {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_entries_are_kept_and_the_size_is_bounded() {
        let log = RecentLog::default();

        assert_eq!(log.text(), None);

        for number in 0..200_000 {
            log.keep(format!("entry {number}\n").as_bytes());
        }

        log.keep(&vec![b'x'; 10 * LONGEST_ENTRY]);

        let text = log.text().unwrap();
        let (before, newest) = text.split_at(text.len() - LONGEST_ENTRY);

        assert!(text.len() <= MOST_BYTES);
        assert!(text.starts_with(b"entry "));
        assert!(before.ends_with(b"entry 199999\n"));
        assert!(newest.starts_with(b"xxx") && newest.ends_with(b"x\n"));
    }
}
