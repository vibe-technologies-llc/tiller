use std::{collections::VecDeque, ops::Range};

use unicode_segmentation::UnicodeSegmentation as _;

const UNDO_DEPTH: usize = 128;
const LONGEST_CONTENT: usize = 4 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Collapse,
    Extend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    Backward,
    Forward,
    WordBackward,
    WordForward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Symbol,
}

impl Class {
    fn of(character: char) -> Self {
        if character.is_whitespace() {
            Self::Space
        } else if character.is_alphanumeric() || character == '_' {
            Self::Word
        } else {
            Self::Symbol
        }
    }
}

struct Run {
    range: Range<usize>,
    class: Class,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    Typing,
    Removing,
    Composing,
    Discrete,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Snapshot {
    content: String,
    selection: Range<usize>,
    reversed: bool,
}

#[derive(Clone, Debug, Default)]
struct History {
    done: VecDeque<Snapshot>,
    undone: Vec<Snapshot>,
    open: Option<(Span, Range<usize>)>,
}

impl History {
    fn resumes(&self, span: Span, selection: &Range<usize>) -> bool {
        match &self.open {
            Some((Span::Composing, _)) => span == Span::Composing,
            Some((open, left)) => *open == span && left == selection,
            None => false,
        }
    }

    fn keep(&mut self, state: Snapshot) {
        if self.done.len() == UNDO_DEPTH {
            self.done.pop_front();
        }

        self.done.push_back(state);
        self.undone.clear();
    }

    fn settle(&mut self, span: Span, selection: Range<usize>) {
        self.open = (span != Span::Discrete).then_some((span, selection));
    }

    fn close(&mut self) {
        self.open = None;
    }
}

fn fitted(text: &str, room: usize) -> &str {
    if text.len() <= room {
        return text;
    }

    let end = (0..=room)
        .rev()
        .find(|&at| text.is_char_boundary(at))
        .unwrap_or(0);
    &text[..end]
}

#[derive(Clone, Debug, Default)]
pub struct Edit {
    content: String,
    selection: Range<usize>,
    reversed: bool,
    history: History,
}

impl Edit {
    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn is_reversed(&self) -> bool {
        self.reversed
    }

    pub fn cursor(&self) -> usize {
        if self.reversed {
            self.selection.start
        } else {
            self.selection.end
        }
    }

    pub fn selected(&self) -> &str {
        self.slice(self.selection.clone())
    }

    pub fn set_content(&mut self, content: String) {
        if content != self.content {
            self.history.keep(self.snapshot());
        }

        self.content = content;

        let end = self.content.len();

        self.selection = end..end;
        self.reversed = false;
        self.history.close();
    }

    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Range<usize> {
        self.edited(Span::Composing, range, text)
    }

    pub fn end_the_composing(&mut self) {
        self.history.close();
    }

    pub fn type_over(&mut self, range: Range<usize>, text: &str) {
        self.edited(Span::Typing, range, text);

        if text.contains(char::is_whitespace) {
            self.history.close();
        }
    }

    pub fn paste(&mut self, text: &str) {
        self.edited(Span::Discrete, self.selection.clone(), text);
    }

    pub fn delete_selection(&mut self) {
        self.edited(Span::Discrete, self.selection.clone(), "");
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.history.done.pop_back() else {
            return false;
        };
        let current = self.snapshot();

        self.history.undone.push(current);
        self.history.close();
        self.restore(previous);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.history.undone.pop() else {
            return false;
        };
        let current = self.snapshot();

        self.history.done.push_back(current);
        self.history.close();
        self.restore(next);
        true
    }

    fn edited(&mut self, span: Span, range: Range<usize>, text: &str) -> Range<usize> {
        let range = self.clamped(range);
        let text = fitted(
            text,
            LONGEST_CONTENT.saturating_sub(self.content.len() - range.len()),
        );

        if self.slice(range.clone()) == text {
            let at = range.end;

            self.selection = at..at;
            self.reversed = false;
            return range;
        }

        if !self.history.resumes(span, &self.selection) {
            self.history.keep(self.snapshot());
        }

        let mut next = String::with_capacity(self.content.len() + text.len());

        next.push_str(self.slice(0..range.start));
        next.push_str(text);
        next.push_str(self.slice(range.end..self.content.len()));

        self.content = next;

        let at = range.start.saturating_add(text.len());

        self.selection = at..at;
        self.reversed = false;
        self.history.settle(span, self.selection.clone());
        range.start..at
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            content: self.content.clone(),
            selection: self.selection.clone(),
            reversed: self.reversed,
        }
    }

    fn restore(&mut self, state: Snapshot) {
        self.content = state.content;
        self.selection = state.selection;
        self.reversed = state.reversed;
    }

    pub fn go(&mut self, motion: Motion, anchor: Anchor) {
        let to = match (motion, anchor, self.selection.is_empty()) {
            (Motion::Left, Anchor::Collapse, false) => self.selection.start,
            (Motion::Right, Anchor::Collapse, false) => self.selection.end,
            _ => self.landing(motion),
        };

        match anchor {
            Anchor::Collapse => self.move_to(to),
            Anchor::Extend => self.select_to(to),
        }
    }

    pub fn remove(&mut self, removal: Removal) {
        if !self.selection.is_empty() {
            self.edited(Span::Discrete, self.selection.clone(), "");
            return;
        }

        let at = self.cursor();
        let range = match removal {
            Removal::Backward => self.previous_grapheme(at)..at,
            Removal::Forward => at..self.next_grapheme(at),
            Removal::WordBackward => self.previous_word(at)..at,
            Removal::WordForward => at..self.next_word(at),
        };

        self.edited(Span::Removing, range, "");
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.content.len();
        self.reversed = false;
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.selection = self.clamped(range);
        self.reversed = false;
    }

    pub fn move_to(&mut self, offset: usize) {
        let at = self.snapped(offset);

        self.selection = at..at;
        self.reversed = false;
    }

    pub fn select_to(&mut self, offset: usize) {
        let to = self.snapped(offset);

        if self.reversed {
            self.selection.start = to;
        } else {
            self.selection.end = to;
        }

        if self.selection.end < self.selection.start {
            self.reversed = !self.reversed;
            self.selection = self.selection.end..self.selection.start;
        }
    }

    pub fn word_at(&self, offset: usize) -> Range<usize> {
        let at = self.boundary(offset);
        let runs = self.runs();

        runs.iter()
            .find(|run| run.range.start <= at && at < run.range.end)
            .or(runs.last())
            .map_or(0..0, |run| run.range.clone())
    }

    fn landing(&self, motion: Motion) -> usize {
        match motion {
            Motion::Left => self.previous_grapheme(self.cursor()),
            Motion::Right => self.next_grapheme(self.cursor()),
            Motion::WordLeft => self.previous_word(self.cursor()),
            Motion::WordRight => self.next_word(self.cursor()),
            Motion::Start => 0,
            Motion::End => self.content.len(),
        }
    }

    fn previous_grapheme(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(at, _)| (at < offset).then_some(at))
            .unwrap_or(0)
    }

    fn next_grapheme(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(at, _)| (at > offset).then_some(at))
            .unwrap_or(self.content.len())
    }

    fn previous_word(&self, offset: usize) -> usize {
        self.runs()
            .iter()
            .rev()
            .filter(|run| run.range.start < offset)
            .find(|run| run.class != Class::Space)
            .map_or(0, |run| run.range.start)
    }

    fn next_word(&self, offset: usize) -> usize {
        self.runs()
            .iter()
            .filter(|run| run.range.end > offset)
            .find(|run| run.class != Class::Space)
            .map_or(self.content.len(), |run| run.range.end)
    }

    fn runs(&self) -> Vec<Run> {
        let word_breaks: Vec<usize> = self
            .content
            .split_word_bound_indices()
            .map(|(at, _)| at)
            .collect();
        let mut runs: Vec<Run> = Vec::new();

        for (at, grapheme) in self.content.grapheme_indices(true) {
            let class = grapheme.chars().next().map_or(Class::Space, Class::of);
            let end = at + grapheme.len();
            match runs.last_mut() {
                Some(run)
                    if run.class == class
                        && (class != Class::Word || word_breaks.binary_search(&at).is_err()) =>
                {
                    run.range.end = end;
                }

                _ => runs.push(Run {
                    range: at..end,
                    class,
                }),
            }
        }
        runs
    }

    fn clamped(&self, range: Range<usize>) -> Range<usize> {
        let start = self.boundary(range.start);
        let end = self.boundary(range.end).max(start);
        start..end
    }

    fn snapped(&self, offset: usize) -> usize {
        let at = self.boundary(offset);
        let before = self
            .content
            .grapheme_indices(true)
            .rev()
            .find_map(|(start, _)| (start <= at).then_some(start))
            .unwrap_or(0);

        if before == at {
            return at;
        }

        let after = self.next_grapheme(at);

        if at - before <= after - at {
            before
        } else {
            after
        }
    }

    fn boundary(&self, offset: usize) -> usize {
        let mut at = offset.min(self.content.len());

        while !self.content.is_char_boundary(at) {
            at = at.saturating_sub(1);
        }
        at
    }

    fn slice(&self, range: Range<usize>) -> &str {
        self.content.get(range).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(content: &str, cursor: usize) -> Edit {
        let mut edit = Edit::default();

        edit.set_content(content.to_owned());
        edit.move_to(cursor);
        edit
    }

    fn typed(text: &str) -> Edit {
        let mut edit = Edit::default();

        for character in text.chars() {
            edit.type_over(edit.selection(), &character.to_string());
        }

        edit
    }

    #[test]
    fn a_selection_grows_and_shrinks_from_where_it_began() {
        let mut edit = holding("voron.local", 5);

        edit.go(Motion::Left, Anchor::Extend);
        edit.go(Motion::Left, Anchor::Extend);

        assert_eq!(edit.selected(), "on");
        assert!(edit.is_reversed());
        assert_eq!(edit.cursor(), 3);

        edit.go(Motion::End, Anchor::Extend);

        assert_eq!(edit.selected(), ".local");
        assert!(!edit.is_reversed());

        edit.go(Motion::Left, Anchor::Collapse);

        assert_eq!(edit.cursor(), 5);
    }

    #[test]
    fn typing_replaces_the_selection_where_the_caret_is() {
        let mut edit = holding("voron.local", 0);

        edit.select(0..5);
        edit.type_over(edit.selection(), "bench");

        assert_eq!(edit.content(), "bench.local");
        assert_eq!(edit.cursor(), 5);
    }

    #[test]
    fn a_letter_with_its_accent_is_one_step_and_one_deletion() {
        let mut edit = holding("e\u{301}cho", 0);

        edit.go(Motion::Right, Anchor::Collapse);

        assert_eq!(edit.cursor(), 3);

        edit.remove(Removal::Backward);

        assert_eq!(edit.content(), "cho");
    }

    #[test]
    fn words_end_at_dots_and_spaces() {
        let mut edit = holding("voron.local one", 15);

        edit.remove(Removal::WordBackward);

        assert_eq!(edit.content(), "voron.local ");

        edit.go(Motion::WordLeft, Anchor::Collapse);

        assert_eq!(edit.cursor(), 6);
        assert_eq!(edit.word_at(2), 0..5);

        edit.move_to(0);
        edit.remove(Removal::WordForward);

        assert_eq!(edit.content(), ".local ");
    }

    #[test]
    fn a_word_typed_and_a_paste_are_each_undone_whole() {
        let mut edit = typed("my printer");

        edit.paste(".local");

        assert!(edit.undo());
        assert_eq!(edit.content(), "my printer");
        assert!(edit.undo());
        assert_eq!(edit.content(), "my ");
        assert!(edit.redo());
        assert_eq!(edit.content(), "my printer");

        edit.type_over(edit.selection(), "s");

        assert!(!edit.redo());
    }

    #[test]
    fn a_word_composed_by_an_input_method_is_one_undo() {
        let mut edit = typed("a ");

        for (range, text) in [(2..2, "k"), (2..3, "ka"), (2..4, "\u{304b}")] {
            edit.replace(range, text);
            edit.select(edit.selection());
        }

        edit.end_the_composing();

        assert_eq!(edit.content(), "a \u{304b}");
        assert!(edit.undo());
        assert_eq!(edit.content(), "a ");
    }

    #[test]
    fn a_paste_is_cut_to_what_a_field_holds_without_splitting_a_character() {
        let mut edit = holding(&"a".repeat(LONGEST_CONTENT - 1), 0);

        edit.paste("\u{e9}");

        assert_eq!(edit.content().len(), LONGEST_CONTENT - 1);
    }

    #[test]
    fn an_offset_inside_a_character_or_past_the_end_is_pulled_back() {
        let mut edit = holding("\u{e9}cho", 1);

        assert_eq!(edit.cursor(), 0);

        edit.move_to(99);

        assert_eq!(edit.cursor(), 5);
    }
}
