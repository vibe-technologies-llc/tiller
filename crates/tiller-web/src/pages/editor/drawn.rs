use tiller_client::{CodeInk, RowPart, ShownRow, Tone};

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
        let looks = row.parts();
        let mut parts = Vec::with_capacity(looks.len() + 1);

        for look in looks {
            if row.caret == Some(look.range.start) {
                parts.push(Part::Caret);
            }

            parts.push(Part::Words(Words::of(row, look)));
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

impl Words {
    fn of(row: &ShownRow, look: RowPart) -> Self {
        let RowPart {
            range,
            ink,
            is_selected,
            is_found,
            is_composed,
            mistake,
        } = look;

        Self {
            text: row.text[range].to_owned(),
            ink,
            is_selected,
            is_found,
            is_composed,
            mistake,
        }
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
