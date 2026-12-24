use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caret {
    anchor: usize,
    head: usize,
    pub(super) wanted_column: Option<usize>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum CaretStep {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    PageUp,
    PageDown,
    TextStart,
    TextEnd,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Removal {
    CharacterBefore,
    CharacterAfter,
    WordBefore,
    WordAfter,
    ToTheLineStart,
    ToTheLineEnd,
    Line,
}

impl Caret {
    pub fn at(place: usize) -> Self {
        Self::selecting(place, place)
    }

    pub fn selecting(anchor: usize, head: usize) -> Self {
        Self {
            anchor,
            head,
            wanted_column: None,
        }
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn head(&self) -> usize {
        self.head
    }

    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn has_a_selection(&self) -> bool {
        self.anchor != self.head
    }

    pub(super) fn wanting(self, column: usize) -> Self {
        Self {
            wanted_column: Some(column),
            ..self
        }
    }

    pub(super) fn to(self, place: usize, selects: bool) -> Self {
        Self::selecting(if selects { self.anchor } else { place }, place)
    }
}
