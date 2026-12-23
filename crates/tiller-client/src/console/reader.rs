#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reader {
    has_seen: Option<u64>,
}

impl Reader {
    pub fn follows(self) -> bool {
        self.has_seen.is_none()
    }

    pub fn scrolled(&mut self, is_at_the_end: bool, newest: Option<u64>) {
        self.has_seen = if is_at_the_end {
            None
        } else {
            self.has_seen.or(newest)
        };
    }

    pub fn shown(&mut self, oldest: Option<u64>) {
        if self.has_seen < oldest {
            self.has_seen = None;
        }
    }

    pub fn unseen(self, shown: impl DoubleEndedIterator<Item = u64>) -> usize {
        self.has_seen.map_or(0, |seen| {
            shown.rev().take_while(|serial| *serial > seen).count()
        })
    }

    pub fn told(unseen: usize) -> Option<String> {
        match unseen {
            0 => None,
            1 => Some("1 new line".to_owned()),
            count => Some(format!("{count} new lines")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_reading_further_up_is_told_of_what_is_new_and_left_there() {
        let mut reader = Reader::default();

        reader.scrolled(false, Some(4));
        reader.scrolled(false, Some(6));
        reader.shown(Some(1));

        assert!(!reader.follows());
        assert_eq!(reader.unseen(1..=7), 3);
        assert_eq!(Reader::told(3).unwrap(), "3 new lines");

        reader.scrolled(true, Some(7));

        assert!(reader.follows());
        assert_eq!(Reader::told(reader.unseen(1..=9)), None);
    }

    #[test]
    fn a_list_that_was_read_anew_is_followed_from_its_end() {
        let mut reader = Reader::default();

        reader.scrolled(false, Some(4));
        reader.shown(Some(5));

        assert!(reader.follows());
    }
}
