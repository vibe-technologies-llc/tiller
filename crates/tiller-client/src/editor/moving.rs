use std::ops::Range;

use super::{
    Editor, Stage,
    caret::{Caret, CaretStep},
    find::Direction,
    rows::LONGEST_SHOWN,
    scroll::{Scroll, Thumb},
    shown::ShownText,
    walking::{
        at_a_character, character_before, first_sign_of_the_line, next_character, next_word,
        word_around, word_before,
    },
};
use crate::format;

impl Editor {
    pub fn caret(&self) -> Caret {
        self.manuscript.caret()
    }

    pub fn scroll(&self) -> Scroll {
        self.scroll
    }

    pub fn thumb(&self) -> Option<Thumb> {
        self.scroll.thumb(self.text().lines())
    }

    pub fn has_room_for(&mut self, rows: f64) {
        let lines = self.manuscript.text().lines();
        let line = self.line_of_the_caret();

        let was_in_sight = self.scroll.in_sight(lines).contains(&line);

        self.scroll.resize(rows, lines);

        if was_in_sight {
            self.scroll.bring(line, lines);
        }
    }

    pub fn line_of_the_caret(&self) -> usize {
        self.manuscript
            .text()
            .line_at(self.manuscript.caret().head())
    }

    pub fn scroll_by(&mut self, rows: f64) {
        self.scroll.by(rows, self.manuscript.text().lines());
    }

    pub fn drag_the_thumb_to(&mut self, from: f64) {
        self.scroll.drag_to(from, self.manuscript.text().lines());
    }

    pub fn go(&mut self, step: CaretStep, selects: bool) {
        if self.suggestions.is_open() && !selects {
            match step {
                CaretStep::Down => return self.suggestions.go_down(),

                CaretStep::Up if self.suggestions.reached().is_some() => {
                    return self.suggestions.go_up();
                }

                _ => {}
            }
        }

        let caret = self.manuscript.caret();
        let text = self.manuscript.text();
        let head = caret.head();
        let selected = caret.range();
        let lets_go = caret.has_a_selection() && !selects;

        let vertical = match step {
            CaretStep::Up => Some(-1),
            CaretStep::Down => Some(1),
            CaretStep::PageUp => Some(-self.rows_of_a_page()),
            CaretStep::PageDown => Some(self.rows_of_a_page()),
            _ => None,
        };

        let moved = if let Some(lines) = vertical {
            self.up_or_down(caret, lines, selects)
        } else {
            let place = match step {
                CaretStep::Left if lets_go => selected.start,
                CaretStep::Right if lets_go => selected.end,
                CaretStep::Left => character_before(text, head),
                CaretStep::Right => next_character(text, head),
                CaretStep::WordLeft => word_before(text, head),
                CaretStep::WordRight => next_word(text, head),
                CaretStep::LineEnd => text.end_of_the_line_with(head),
                CaretStep::TextStart => 0,
                CaretStep::TextEnd => text.len(),

                CaretStep::LineStart => {
                    let first_sign = first_sign_of_the_line(text, head);

                    if head == first_sign {
                        text.start_of_the_line_with(head)
                    } else {
                        first_sign
                    }
                }

                _ => head,
            };

            caret.to(place, selects)
        };

        if matches!(step, CaretStep::PageUp | CaretStep::PageDown) {
            let rows = self.rows_of_a_page();

            #[allow(clippy::cast_precision_loss)]
            self.scroll_by(if step == CaretStep::PageUp {
                -(rows as f64)
            } else {
                rows as f64
            });
        }

        self.place(moved);
    }

    #[allow(clippy::cast_possible_truncation)]
    fn rows_of_a_page(&self) -> isize {
        (self.scroll.rows() as isize - 1).max(1)
    }

    fn up_or_down(&self, caret: Caret, lines: isize, selects: bool) -> Caret {
        let text = self.manuscript.text();
        let line = text.line_at(caret.head());
        let column = caret
            .wanted_column
            .unwrap_or_else(|| self.column_of(caret.head()));

        let place = match line.checked_add_signed(lines) {
            None if line == 0 => 0,
            None => self.place_at_the_column(0, column),
            Some(wanted) if wanted >= text.lines() && line + 1 == text.lines() => text.len(),
            Some(wanted) => self.place_at_the_column(wanted.min(text.lines() - 1), column),
        };

        caret.to(place, selects).wanting(column)
    }

    pub(super) fn shown_line(&self, start: usize) -> ShownText {
        let text = self.manuscript.text();
        let end = text.end_of_the_line_with(start).min(start + LONGEST_SHOWN);

        ShownText::of(&text.read(start..end))
    }

    pub(super) fn column_of(&self, place: usize) -> usize {
        let start = self.manuscript.text().start_of_the_line_with(place);

        self.shown_line(start).column_at(place - start)
    }

    fn place_at_the_column(&self, line: usize, column: usize) -> usize {
        let text = self.manuscript.text();
        let start = text.start_of_line(line);

        at_a_character(
            text,
            start + self.shown_line(start).written_at_column(column),
        )
    }

    fn place_in_a_row(&self, line: usize, byte: usize) -> usize {
        let text = self.manuscript.text();
        let start = text.start_of_line(line.min(text.lines() - 1));

        at_a_character(text, start + self.shown_line(start).written_at(byte))
    }

    pub(super) fn place(&mut self, caret: Caret) {
        self.composed = None;
        self.manuscript.place(caret);
        self.suggestions.close();
        self.show_the_caret();
    }

    fn place_in_the_row(&mut self, caret: Caret, row: usize) {
        let was_at = self.scroll;

        self.place(caret);
        self.scroll = was_at;
        self.scroll
            .bring_what_was_pressed(row, self.manuscript.text().lines());
    }

    pub(super) fn show_the_caret(&mut self) {
        self.scroll
            .bring(self.line_of_the_caret(), self.manuscript.text().lines());
    }

    pub fn press_at(&mut self, row: usize, byte: usize, selects: bool) {
        let place = self.place_in_a_row(row, byte);

        self.place_in_the_row(self.manuscript.caret().to(place, selects), row);
    }

    pub fn press_for_a_menu(&mut self, row: usize, byte: usize) {
        let place = self.place_in_a_row(row, byte);

        if !self.is_within_the_selection(place, row) {
            self.press_at(row, byte, false);
        }
    }

    fn is_within_the_selection(&self, place: usize, row: usize) -> bool {
        let text = self.manuscript.text();
        let selected = self.manuscript.caret().range();
        let start_of_the_row = text.start_of_line(row.min(text.lines() - 1));

        let is_at_its_end = place == selected.end && start_of_the_row < selected.end;

        !selected.is_empty() && (selected.contains(&place) || is_at_its_end)
    }

    pub fn select_the_word_at(&mut self, row: usize, byte: usize) {
        let place = self.place_in_a_row(row, byte);
        let word = word_around(self.manuscript.text(), place);

        self.place_in_the_row(Caret::selecting(word.start, word.end), row);
    }

    pub fn select_the_line_at(&mut self, row: usize) {
        let text = self.manuscript.text();
        let start = text.start_of_line(row.min(text.lines() - 1));

        let end = text.end_with_the_break(start);

        self.place_in_the_row(Caret::selecting(start, end), row);
    }

    pub fn select_all(&mut self) {
        self.composed = None;
        self.suggestions.close();
        self.manuscript
            .place(Caret::selecting(0, self.manuscript.text().len()));
    }

    pub(super) fn select(&mut self, range: &Range<usize>) {
        self.place(Caret::selecting(range.start, range.end));
    }

    pub fn go_to_line(&mut self, number: usize) {
        let text = self.manuscript.text();
        let line = number.clamp(1, text.lines()) - 1;

        self.place(Caret::at(text.start_of_line(line)));
    }

    pub fn place_in_words(&self) -> Option<String> {
        if !matches!(self.stage, Stage::Open { .. }) {
            return None;
        }

        let text = self.manuscript.text();
        let caret = self.manuscript.caret();

        let line = text.line_at(caret.head()) + 1;
        let column = self.column_of(caret.head()) + 1;

        let selected = caret.range();
        let place = format!("Line {line} of {}, column {column}", text.lines());

        Some(if caret.has_a_selection() {
            let first = text.line_at(selected.start);
            let last = text.line_at(selected.end - 1);
            let is_within_a_line = text.line_at(selected.end) == first;

            let chosen = if is_within_a_line {
                format::counted(text.characters_in(selected), "character")
            } else {
                format::counted(last - first + 1, "line")
            };

            format!("{place}, {chosen} chosen")
        } else {
            place
        })
    }

    pub fn line_in_words(&self) -> String {
        let line = self.line_of_the_caret();
        let start = self.manuscript.text().start_of_line(line);
        let written = self.shown_line(start).text;

        match written.trim() {
            "" => format!("Line {}, empty", line + 1),
            written => format!("Line {}, {written}", line + 1),
        }
    }

    pub fn look_for(&mut self, words: &str, minds_case: bool) {
        self.search.look_for(words, minds_case);
    }

    pub fn search_in_words(&self) -> Option<String> {
        self.search.in_words(&self.manuscript.caret().range())
    }

    pub fn go_to_a_match(&mut self, direction: Direction) {
        if !self.search.is_settled() {
            self.search.goes_to = Some(direction);
            return;
        }

        let selected = self.manuscript.caret().range();

        if let Some(found) = self.search.one_from(&selected, direction) {
            self.select(&found);
        }
    }

    pub fn go_to_a_mistake(&mut self, index: usize) {
        if let Some(place) = self.mistakes.place(index) {
            self.place(Caret::at(place.start));
        }
    }

    pub(super) fn go_to_the_worst_mistake(&mut self) {
        if let Some(worst) = self.mistakes.worst() {
            self.go_to_a_mistake(worst);
        }
    }

    pub fn go_to_the_next_mistake(&mut self) {
        let next = self.mistakes.after(self.manuscript.caret().head());

        if let Some(next) = next {
            self.go_to_a_mistake(next);
        }
    }

    pub fn has_mistakes(&self) -> bool {
        !self.mistakes.is_empty()
    }
}
