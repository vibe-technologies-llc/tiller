use std::ops::Range;

use super::{CodeInk, ShownRow};
use crate::Tone;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowPart {
    pub range: Range<usize>,
    pub ink: CodeInk,
    pub is_selected: bool,
    pub is_found: bool,
    pub is_composed: bool,
    pub mistake: Option<Tone>,
}

impl ShownRow {
    pub fn parts(&self) -> Vec<RowPart> {
        self.edges()
            .windows(2)
            .map(|pair| self.part(pair[0]..pair[1]))
            .collect()
    }

    fn edges(&self) -> Vec<usize> {
        let ranges = self
            .spans
            .iter()
            .map(|span| &span.range)
            .chain(self.mistakes.iter().map(|mistake| &mistake.range))
            .chain(&self.selected)
            .chain(&self.composed)
            .chain(&self.found);

        let mut edges: Vec<_> = ranges
            .flat_map(|range| [range.start, range.end])
            .chain(self.caret)
            .chain([0, self.text.len()])
            .collect();

        edges.sort_unstable();
        edges.dedup();
        edges
    }

    fn part(&self, range: Range<usize>) -> RowPart {
        let is_within = |whole: &Range<usize>| whole.start <= range.start && range.end <= whole.end;

        RowPart {
            ink: self
                .spans
                .iter()
                .find(|span| is_within(&span.range))
                .map_or(CodeInk::Plain, |span| span.ink),
            is_selected: self.selected.as_ref().is_some_and(is_within),
            is_found: self.found.iter().any(is_within),
            is_composed: self.composed.as_ref().is_some_and(is_within),
            mistake: self
                .mistakes
                .iter()
                .filter(|mistake| is_within(&mistake.range))
                .map(|mistake| mistake.tone)
                .max_by_key(|tone| *tone == Tone::Danger),
            range,
        }
    }
}
