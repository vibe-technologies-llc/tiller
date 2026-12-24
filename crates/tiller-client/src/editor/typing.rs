use std::ops::Range;

use tiller_gcode::language::LineState;

use super::{
    CodeLanguage, Editor, Formatting, FoundInstruction, ShownExplanation,
    caret::{Caret, CaretStep, Removal},
    manuscript::{Hand, Swap},
    suggestions::AskedAt,
    text::Text,
    walking::{character_before, next_character, next_word, word_before},
};

const LONGEST_EXPLAINED: usize = 16 * 1024;
const CRLF: &str = "\r\n";
const LF: &str = "\n";

impl Editor {
    pub fn type_text(&mut self, typed: &str) {
        let replaced = self
            .composed
            .take()
            .unwrap_or_else(|| self.manuscript.caret().range());

        self.put_text(replaced, typed);
    }

    pub(super) fn put_text(&mut self, replaced: Range<usize>, typed: &str) {
        if !self.is_open() || typed.is_empty() && replaced.is_empty() {
            return;
        }

        if typed.contains(['\n', '\r']) {
            return self.paste_over(replaced, typed);
        }

        let starts_with_a_gap = typed.starts_with(char::is_whitespace);
        let follows_a_gap = replaced
            .start
            .checked_sub(1)
            .and_then(|before| self.manuscript.text().byte(before))
            .is_some_and(|byte| byte.is_ascii_whitespace());

        let hand = Hand::Types {
            begins_a_word: follows_a_gap && !starts_with_a_gap,
        };

        self.write(replaced, typed, hand);
        self.suggest(false);
    }

    fn write(&mut self, replaced: Range<usize>, text: &str, hand: Hand) {
        let end = replaced.start + text.len();

        self.manuscript.swap(
            Swap {
                range: replaced,
                text: Text::from(text.as_bytes()),
            },
            hand,
            Caret::at(end),
        );
        self.has_changed();
        self.show_the_caret();
    }

    pub(super) fn has_changed(&mut self) {
        let moved = self.manuscript.take_moved();

        if moved.is_empty() {
            return;
        }

        if let Formatting::Running(wish) = &self.formatting {
            wish.call_off();
            self.formatting = Formatting::Nothing;
        }

        let first = moved
            .iter()
            .map(|change| change.at)
            .min()
            .unwrap_or_default();

        self.forget_the_state_after(first);
        self.search.moved(&moved);
        self.mistakes.moved(&moved);

        if self.checked_config.take().is_some() {
            self.trying.forget();
        }

        self.saving.forget_what_was_said();
        self.suggestions.close();
        self.was_touched = true;

        let lines = self.manuscript.text().lines();

        self.scroll.by(0.0, lines);
    }

    fn line_ending(&self, at: usize) -> &'static str {
        let text = self.manuscript.text();
        let line_break = text
            .break_after(at)
            .or_else(|| text.start_of_the_line_with(at).checked_sub(1));

        let has_two_signs = line_break
            .and_then(|at| at.checked_sub(1))
            .is_some_and(|before| text.byte(before) == Some(b'\r'));

        if has_two_signs { CRLF } else { LF }
    }

    pub fn enter(&mut self) {
        if self.suggestions.reached().is_some() {
            self.take_the_reached_suggestion();
            return;
        }

        if !self.is_open() {
            return;
        }

        let replaced = self.manuscript.caret().range();
        let text = self.manuscript.text();

        let start = text.start_of_the_line_with(replaced.start);

        let indentation: String = text
            .read(start..replaced.start)
            .iter()
            .map_while(|byte| matches!(byte, b' ' | b'\t').then_some(char::from(*byte)))
            .collect();
        let ending = self.line_ending(replaced.start);

        self.write(
            replaced,
            &format!("{ending}{indentation}"),
            Hand::DoesOneThing,
        );
    }

    pub fn paste(&mut self, pasted: &str) {
        self.composed = None;

        if self.is_open() {
            self.paste_over(self.manuscript.caret().range(), pasted);
        }
    }

    fn paste_over(&mut self, replaced: Range<usize>, pasted: &str) {
        let ending = self.line_ending(replaced.start);
        let plain = pasted.replace(CRLF, LF).replace('\r', LF);

        let written = if ending == LF {
            plain
        } else {
            plain.replace(LF, ending)
        };

        self.write(replaced, &written, Hand::DoesOneThing);
    }

    pub fn copied(&self) -> Option<String> {
        let selected = self.manuscript.caret().range();
        let bytes = self.manuscript.text().read(selected);

        (!bytes.is_empty()).then(|| String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn cut(&mut self) -> Option<String> {
        let copied = self.copied()?;

        self.remove(Removal::CharacterBefore);
        Some(copied)
    }

    pub fn remove(&mut self, removal: Removal) {
        if !self.is_open() {
            return;
        }

        self.composed = None;

        let text = self.manuscript.text();
        let caret = self.manuscript.caret();
        let at = caret.head();

        if caret.has_a_selection() && removal != Removal::Line {
            return self.write(caret.range(), "", Hand::DoesOneThing);
        }

        let (range, hand) = match removal {
            Removal::CharacterBefore => (character_before(text, at)..at, Hand::RemovesBefore),
            Removal::CharacterAfter => (at..next_character(text, at), Hand::RemovesAfter),
            Removal::WordBefore => (word_before(text, at)..at, Hand::RemovesBefore),
            Removal::WordAfter => (at..next_word(text, at), Hand::RemovesAfter),

            Removal::ToTheLineStart => (text.start_of_the_line_with(at)..at, Hand::DoesOneThing),

            Removal::ToTheLineEnd => (at..text.end_of_the_line_with(at), Hand::DoesOneThing),

            Removal::Line => {
                let selected = caret.range();

                (
                    text.start_of_the_line_with(selected.start)
                        ..text.end_with_the_break(selected.end),
                    Hand::DoesOneThing,
                )
            }
        };

        if !range.is_empty() {
            self.write(range, "", hand);
        }
    }

    pub fn undo(&mut self) {
        self.composed = None;

        if self.is_open() && self.manuscript.undo() {
            self.has_changed();
            self.show_the_caret();
        }
    }

    pub fn redo(&mut self) {
        self.composed = None;

        if self.is_open() && self.manuscript.redo() {
            self.has_changed();
            self.show_the_caret();
        }
    }

    pub fn format(&mut self) {
        if self.is_open() && self.language().can_format() {
            self.formatting = Formatting::Due;
        }
    }

    pub fn mend(&mut self, index: usize) {
        if !self.is_open() {
            return;
        }

        if let Some(swap) = self.mistakes.mend(index) {
            let caret = Caret::at(swap.range.start + swap.text.len());

            self.composed = None;
            self.manuscript.swap(swap, Hand::DoesOneThing, caret);
            self.has_changed();
            self.show_the_caret();
        }
    }

    pub fn put_in(&mut self, found: &FoundInstruction) {
        if !self.is_open() {
            return;
        }

        self.composed = None;

        let text = self.manuscript.text();
        let head = self.manuscript.caret().head();

        let line = text.start_of_the_line_with(head)..text.end_of_the_line_with(head);
        let written = text.read(line.clone());
        let is_blank = written.trim_ascii().is_empty();

        let indentation: String = written
            .iter()
            .map_while(|byte| matches!(byte, b' ' | b'\t').then_some(char::from(*byte)))
            .collect();
        let ending = self.line_ending(head);

        let (range, before) = if is_blank {
            (line, indentation)
        } else {
            (line.end..line.end, format!("{ending}{indentation}"))
        };

        let start = range.start + before.len();
        let value = first_value(&found.example).map_or(
            start + found.example.len()..start + found.example.len(),
            |value| start + value.start..start + value.end,
        );

        self.manuscript.swap(
            Swap {
                range,
                text: Text::from(format!("{before}{}", found.example).as_bytes()),
            },
            Hand::DoesOneThing,
            Caret::selecting(value.start, value.end),
        );
        self.has_changed();
        self.show_the_caret();
    }

    pub(super) fn line_with_the_caret(&mut self) -> Option<(Vec<u8>, LineState, usize)> {
        let head = self.manuscript.caret().head();
        let text = self.manuscript.text();

        let line = text.start_of_the_line_with(head)..text.end_of_the_line_with(head);

        if line.len() > LONGEST_EXPLAINED {
            return None;
        }

        let written = text.read(line.clone()).into_owned();
        let state = self.state_before(line.start);

        Some((written, state, head - line.start))
    }

    pub(super) fn suggest(&mut self, was_just_completed: bool) {
        if !self.language().is_known() {
            return;
        }

        let Some((line, before, caret)) = self.line_with_the_caret() else {
            return;
        };

        if self.language() == CodeLanguage::Configuration
            && str::from_utf8(&line)
                .ok()
                .and_then(|line| before.gcode_in(line))
                .is_none()
        {
            let start = self.manuscript.caret().head() - caret;
            let above = self
                .manuscript
                .text()
                .read(start.saturating_sub(LONGEST_EXPLAINED)..start);

            self.suggestions
                .suggest_configuration(&line, caret, &above, &self.knowledge);
            return;
        }

        self.suggestions.suggest(
            &AskedAt {
                line: &line,
                before,
                caret,
                was_just_completed,
            },
            &self.knowledge,
        );
    }

    pub fn take_a_suggestion(&mut self, index: usize) -> bool {
        let Some(taken) = self.suggestions.list().get(index).cloned() else {
            return false;
        };

        let line = self
            .manuscript
            .text()
            .start_of_the_line_with(self.manuscript.caret().head());
        let replaced = line + taken.replaces.start..line + taken.replaces.end;

        self.composed = None;
        self.write(replaced, &taken.writes, Hand::DoesOneThing);

        if taken.writes.ends_with(' ') {
            self.suggest(true);
        }

        true
    }

    pub fn take_the_reached_suggestion(&mut self) -> bool {
        self.take_a_suggestion(self.suggestions.reached().unwrap_or_default())
    }

    pub fn close_the_suggestions(&mut self) -> bool {
        self.suggestions.close()
    }

    pub fn explanation(&mut self) -> Option<ShownExplanation> {
        if !self.is_open() || !self.language().is_known() {
            return None;
        }

        let (line, before, at) = self.line_with_the_caret()?;

        self.knowledge
            .reference
            .explain(&line, before, at)
            .map(ShownExplanation::of)
    }

    pub(super) fn caret_after(&self, swaps: &[Swap]) -> Caret {
        let caret = self.manuscript.caret();

        let goes_on_after = |swap: &Swap, place: usize| {
            swap.range.start == place && matches!(swap.text.byte(0), Some(b'\r' | b'\n'))
        };

        let carried = |place: usize| {
            swaps
                .iter()
                .filter(|swap| swap.range.end <= place && !goes_on_after(swap, place))
                .fold(place, |place, swap| {
                    place + swap.text.len() - swap.range.len()
                })
        };

        Caret::selecting(carried(caret.anchor()), carried(caret.head()))
    }

    pub fn escape(&mut self) -> bool {
        if self.close_the_suggestions() {
            return true;
        }

        if self.search.is_open() {
            self.search.look_for("", false);
            return true;
        }

        if self.manuscript.caret().has_a_selection() {
            self.go(CaretStep::Right, false);
            return true;
        }

        false
    }
}

fn first_value(example: &str) -> Option<Range<usize>> {
    let first_word = example.find(' ')? + 1;
    let word_end = example[first_word..]
        .find(' ')
        .map_or(example.len(), |gap| first_word + gap);

    let word = &example[first_word..word_end];
    let value = word.find('=').map_or(1, |sign| sign + 1).min(word.len());

    Some(first_word + value..word_end)
}
