use std::ops::Range;

use memchr::memmem::Finder;

use super::{errand::Wish, manuscript::Moved, text::Text};

const PIECE: usize = 256 * 1024;
const MOST_KEPT: usize = 1_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Forward,
    Backward,
}

#[derive(Clone, Debug)]
pub struct Hunt {
    finder: Finder<'static>,
    minds_case: bool,
    from: usize,
    at: usize,
    has_turned_around: bool,
    ahead: Vec<usize>,
    behind: Vec<usize>,
    looked_at: usize,
    most: usize,
}

#[derive(Debug, Default)]
pub struct Search {
    words: String,
    minds_case: bool,
    length: usize,
    found: Vec<usize>,
    has_more: bool,
    pub(super) stage: SearchStage,
    pub(super) goes_to: Option<Direction>,
}

#[derive(Clone, Debug, Default)]
pub(super) enum SearchStage {
    #[default]
    Nothing,
    Due,
    Running(Wish),
    Done,
}

impl Hunt {
    pub fn new(words: &str, minds_case: bool, from: usize) -> Self {
        let words = if minds_case {
            words.to_owned()
        } else {
            words.to_ascii_lowercase()
        };

        Self {
            finder: Finder::new(&words).into_owned(),
            minds_case,
            from,
            at: from,
            has_turned_around: false,
            ahead: Vec::new(),
            behind: Vec::new(),
            looked_at: 0,
            most: MOST_KEPT,
        }
    }

    pub fn looked_at(&self) -> usize {
        self.looked_at
    }

    fn has_enough(&self) -> bool {
        self.ahead.len() + self.behind.len() >= self.most
    }

    pub fn go_on(&mut self, text: &Text) -> bool {
        let length = self.finder.needle().len();

        if length == 0 {
            return false;
        }

        let end = if self.has_turned_around {
            text.len().min(self.from + length - 1)
        } else {
            text.len()
        };
        let until = end.min(self.at + PIECE + length - 1);
        let written = text.read(self.at..until);

        let lowered = (!self.minds_case).then(|| written.to_ascii_lowercase());
        let searched = lowered.as_deref().unwrap_or(&written);

        let mut next = 0;

        while let Some(found) = self.finder.find(&searched[next..]) {
            let place = self.at + next + found;

            if self.has_turned_around {
                self.behind.push(place);
            } else {
                self.ahead.push(place);
            }

            next += found + length;

            if self.has_enough() {
                return false;
            }
        }

        let reached = (self.at + next).max((until + 1).saturating_sub(length));

        self.looked_at += reached.saturating_sub(self.at);
        self.at = reached;

        if until < end {
            return true;
        }

        if self.has_turned_around || self.from == 0 {
            return false;
        }

        self.has_turned_around = true;
        self.at = 0;
        true
    }

    fn found(self) -> (Vec<usize>, bool) {
        let has_more = self.has_enough();
        let length = self.finder.needle().len();

        let mut found = self.behind;
        let first_ahead = self.ahead.first().copied().unwrap_or(usize::MAX);

        while found.last().is_some_and(|last| last + length > first_ahead) {
            found.pop();
        }

        found.extend(self.ahead);
        (found, has_more)
    }
}

impl Search {
    pub const LABEL: &str = "Find in the text";
    pub const LETTER: char = 'f';
    pub const NEXT: &str = "Next";
    pub const PREVIOUS: &str = "Previous";
    pub const MINDS_CASE: &str = "Match upper and lower case";

    pub fn words(&self) -> &str {
        &self.words
    }

    pub fn minds_case(&self) -> bool {
        self.minds_case
    }

    pub fn is_open(&self) -> bool {
        !self.words.is_empty()
    }

    pub(super) fn look_for(&mut self, words: &str, minds_case: bool) {
        self.call_off();

        *self = Self {
            words: words.to_owned(),
            length: words.len(),
            minds_case,
            stage: if words.is_empty() {
                SearchStage::Nothing
            } else {
                SearchStage::Due
            },
            goes_to: Some(Direction::Forward),
            ..Self::default()
        };
    }

    pub(super) fn look_again(&mut self) {
        if !self.words.is_empty() {
            self.call_off();
            self.stage = SearchStage::Due;
        }
    }

    fn call_off(&self) {
        if let SearchStage::Running(wish) = &self.stage {
            wish.call_off();
        }
    }

    pub(super) fn begin(&mut self, from: usize, wish: Wish) -> Hunt {
        self.stage = SearchStage::Running(wish);

        Hunt::new(&self.words, self.minds_case, from)
    }

    pub(super) fn took(&mut self, hunt: Hunt) {
        (self.found, self.has_more) = hunt.found();
        self.stage = SearchStage::Done;
    }

    pub(super) fn is_settled(&self) -> bool {
        matches!(self.stage, SearchStage::Done)
    }

    pub(super) fn moved(&mut self, moved: &[Moved]) {
        if self.words.is_empty() {
            return;
        }

        for change in moved {
            self.found.retain_mut(|place| {
                change
                    .carry(&(*place..*place + self.length))
                    .is_some_and(|carried| {
                        *place = carried.start;
                        true
                    })
            });
        }

        self.look_again();
    }

    pub(super) fn within(&self, range: &Range<usize>) -> impl Iterator<Item = Range<usize>> {
        let first = self
            .found
            .partition_point(|place| place + self.length <= range.start);
        let end = range.end;

        self.found[first..]
            .iter()
            .take_while(move |place| **place < end)
            .map(|place| *place..place + self.length)
    }

    pub(super) fn one_from(
        &self,
        selected: &Range<usize>,
        direction: Direction,
    ) -> Option<Range<usize>> {
        let is_on_one = self.reached(selected).is_some();

        let place = match direction {
            Direction::Forward => {
                let from = selected.start + usize::from(is_on_one);
                let next = self.found.partition_point(|place| *place < from);

                self.found.get(next).or(self.found.first())
            }

            Direction::Backward => self.found
                [..self.found.partition_point(|place| *place < selected.start)]
                .last()
                .or(self.found.last()),
        }?;

        Some(*place..place + self.length)
    }

    fn reached(&self, selected: &Range<usize>) -> Option<usize> {
        self.found
            .binary_search(&selected.start)
            .ok()
            .filter(|_| selected.len() == self.length)
    }

    pub(super) fn in_words(&self, selected: &Range<usize>) -> Option<String> {
        Some(match (&self.stage, self.found.len()) {
            (SearchStage::Nothing, _) => return None,
            (SearchStage::Due | SearchStage::Running(_), 0) => "Looking…".to_owned(),
            (SearchStage::Done, 0) => "Not found".to_owned(),

            (_, count) if self.has_more => format!("More than {count} found"),

            (_, count) => match self.reached(selected) {
                Some(place) => format!("{} of {count}", place + 1),
                None => format!("{count} found"),
            },
        })
    }

    #[cfg(test)]
    pub(super) fn found_at(&self) -> &[usize] {
        &self.found
    }
}

#[cfg(test)]
impl Hunt {
    pub fn keeping_at_most(self, most: usize) -> Self {
        Self { most, ..self }
    }
}
