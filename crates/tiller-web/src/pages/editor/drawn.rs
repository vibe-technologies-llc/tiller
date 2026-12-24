use std::ops::Range;

use tiller_client::{CodeInk, ShownRow, Tone};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct DrawnRow {
    pub number: usize,
    pub parts: Vec<Part>,
    pub has_the_caret: bool,
    pub is_selected_to_the_edge: bool,
    pub is_cut: bool,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Part {
    Caret,
    Words(Words),
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    pub ink: CodeInk,
    pub is_selected: bool,
    pub is_found: bool,
    pub is_composed: bool,
    pub mistake: Option<Tone>,
}

impl DrawnRow {
    pub fn of(row: &ShownRow) -> Self {
        let edges = edges_of(row);
        let mut parts = Vec::with_capacity(edges.len());

        for pair in edges.windows(2) {
            if row.caret == Some(pair[0]) {
                parts.push(Part::Caret);
            }

            parts.push(Part::Words(words_between(row, pair[0]..pair[1])));
        }

        if row.caret == Some(row.text.len()) {
            parts.push(Part::Caret);
        }

        Self {
            number: row.number,
            parts,
            has_the_caret: row.has_the_caret,
            is_selected_to_the_edge: row.is_selected_to_the_edge,
            is_cut: row.is_cut,
        }
    }
}

fn edges_of(row: &ShownRow) -> Vec<usize> {
    let ranges = row
        .spans
        .iter()
        .map(|span| &span.range)
        .chain(row.mistakes.iter().map(|mistake| &mistake.range))
        .chain(&row.selected)
        .chain(&row.composed)
        .chain(&row.found);

    let mut edges: Vec<_> = ranges
        .flat_map(|range| [range.start, range.end])
        .chain(row.caret)
        .chain([0, row.text.len()])
        .collect();

    edges.sort_unstable();
    edges.dedup();
    edges
}

fn words_between(row: &ShownRow, range: Range<usize>) -> Words {
    let is_within = |whole: &Range<usize>| whole.start <= range.start && range.end <= whole.end;

    Words {
        ink: row
            .spans
            .iter()
            .find(|span| is_within(&span.range))
            .map_or(CodeInk::Plain, |span| span.ink),
        is_selected: row.selected.as_ref().is_some_and(is_within),
        is_found: row.found.iter().any(is_within),
        is_composed: row.composed.as_ref().is_some_and(is_within),
        mistake: row
            .mistakes
            .iter()
            .filter(|mistake| is_within(&mistake.range))
            .map(|mistake| mistake.tone)
            .max_by_key(|tone| *tone == Tone::Danger),
        text: row.text[range].to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use tiller_client::{InkSpan, Underline};

    use super::*;

    fn row() -> ShownRow {
        ShownRow {
            index: 1,
            number: 2,
            text: "M140 S600".to_owned(),
            spans: vec![
                InkSpan {
                    range: 0..5,
                    ink: CodeInk::Heating,
                },
                InkSpan {
                    range: 5..9,
                    ink: CodeInk::Numbers,
                },
            ],
            is_cut: false,
            has_the_caret: true,
            caret: Some(7),
            selected: Some(3..7),
            is_selected_to_the_edge: false,
            composed: None,
            found: Vec::new(),
            mistakes: vec![Underline {
                range: 6..9,
                tone: Tone::Danger,
            }],
        }
    }

    fn told(row: &DrawnRow) -> Vec<String> {
        row.parts
            .iter()
            .map(|part| match part {
                Part::Caret => "|".to_owned(),
                Part::Words(words) => format!(
                    "{}{}{}",
                    words.text,
                    if words.is_selected { " chosen" } else { "" },
                    if words.mistake.is_some() {
                        " wrong"
                    } else {
                        ""
                    }
                ),
            })
            .collect()
    }

    #[test]
    fn a_line_falls_into_pieces_wherever_its_looks_change() {
        assert_eq!(
            told(&DrawnRow::of(&row())),
            [
                "M14",
                "0  chosen",
                "S chosen",
                "6 chosen wrong",
                "|",
                "00 wrong"
            ]
        );
    }

    #[test]
    fn an_empty_line_shows_the_caret_and_one_without_it_nothing() {
        let empty = ShownRow {
            text: String::new(),
            spans: Vec::new(),
            caret: Some(0),
            selected: None,
            mistakes: Vec::new(),
            ..row()
        };
        let elsewhere = ShownRow {
            caret: None,
            has_the_caret: false,
            ..empty.clone()
        };

        assert_eq!(told(&DrawnRow::of(&empty)), ["|"]);
        assert_eq!(DrawnRow::of(&elsewhere).parts, []);
    }
}
