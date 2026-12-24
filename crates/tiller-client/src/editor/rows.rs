use std::ops::Range;

use tiller_gcode::language::LineState;

use super::{
    CodeInk, CodeLanguage, Editor, EditorRoom, InkSpan,
    ink::inked,
    manuscript::{Hand, Swap},
    mistakes::Underline,
    shown::{ShownText, byte_after, units_before},
    text::Text,
};
use crate::editor::caret::Caret;

pub const LONGEST_SHOWN: usize = 16 * 1024;
const LONGEST_COMPOSED_IN: usize = 4 * 1024;
const LOOKED_BACK_AT_ONCE: usize = 64 * 1024;
const LOOKED_BACK_AT_MOST: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownState {
    pub(super) line: usize,
    pub(super) state: LineState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownRow {
    pub index: usize,
    pub number: usize,
    pub text: String,
    pub spans: Vec<InkSpan>,
    pub is_cut: bool,
    pub has_the_caret: bool,
    pub caret: Option<usize>,
    pub selected: Option<Range<usize>>,
    pub is_selected_to_the_edge: bool,
    pub composed: Option<Range<usize>>,
    pub found: Vec<Range<usize>>,
    pub mistakes: Vec<Underline>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputWindow {
    pub text: String,
    pub selected: Range<usize>,
    pub is_reversed: bool,
    pub composed: Option<Range<usize>>,
}

impl ShownRow {
    pub const CUT: &str = "This line goes on. The rest of it is too long to be shown";

    pub fn byte_after(&self, units: usize) -> usize {
        byte_after(&self.text, units)
    }

    pub fn units_before(&self, byte: usize) -> usize {
        units_before(&self.text, byte)
    }
}

impl Editor {
    pub fn lines(&self) -> usize {
        self.manuscript.text().lines()
    }

    pub fn rows(&mut self) -> Vec<ShownRow> {
        let text = self.manuscript.text().clone();
        let in_sight = self.scroll.in_sight(text.lines());
        let language = self.language();

        let mut start = text.start_of_line(in_sight.start);

        let mut state = self.state_before(start);
        let mut rows = Vec::with_capacity(in_sight.len());

        for index in in_sight {
            let end = text.end_of_the_line_with(start);
            let next = text.end_with_the_break(end);
            let is_cut = end - start > LONGEST_SHOWN;
            let line = start..end.min(start + LONGEST_SHOWN);
            let written = text.read(line.clone());

            let spans = if language.is_known() {
                let (spans, after) = self.knowledge.reference.colour(&written, state);

                state = after;
                inked(spans)
            } else {
                vec![InkSpan {
                    range: 0..written.len(),
                    ink: CodeInk::Plain,
                }]
            };

            rows.push(self.row(index, &line, &written, spans, is_cut, end));
            start = next;
        }

        rows
    }

    fn row(
        &self,
        index: usize,
        line: &Range<usize>,
        written: &[u8],
        spans: Vec<InkSpan>,
        is_cut: bool,
        end: usize,
    ) -> ShownRow {
        let shown = ShownText::of(written);
        let caret = self.manuscript.caret();
        let selected = caret.range();

        let within = |range: &Range<usize>| {
            let clipped = range.start.max(line.start)..range.end.min(line.end);

            (clipped.start < clipped.end)
                .then(|| shown.shown_range(&(clipped.start - line.start..clipped.end - line.start)))
        };
        let has_the_caret = (line.start..=end).contains(&caret.head());

        ShownRow {
            index,
            number: index + 1,
            spans: spans
                .into_iter()
                .map(|span| InkSpan {
                    range: shown.shown_range(&span.range),
                    ..span
                })
                .filter(|span| !span.range.is_empty())
                .collect(),
            is_cut,
            has_the_caret,
            caret: has_the_caret.then(|| shown.shown_at(caret.head() - line.start)),
            selected: within(&selected),
            is_selected_to_the_edge: selected.start <= end && selected.end > end,
            composed: self.composed.as_ref().and_then(within),
            found: self
                .search
                .within(line)
                .filter_map(|found| within(&found))
                .collect(),
            mistakes: self
                .mistakes
                .within(line)
                .filter_map(|mistake| {
                    let wide = mistake.range.start
                        ..mistake.range.end.max(mistake.range.start + 1).min(line.end);

                    Some(Underline {
                        range: within(&wide)?,
                        ..mistake
                    })
                })
                .collect(),
            text: shown.text,
        }
    }

    pub(super) fn state_before(&mut self, line: usize) -> LineState {
        let language = self.language();

        let state = match language {
            CodeLanguage::Unexplained => return LineState::FILE,
            CodeLanguage::Macro => self.follow(0, LineState::MACRO, line),

            CodeLanguage::Configuration => {
                let count = self
                    .configuration_states
                    .partition_point(|known| known.line <= line);

                if let Some(known) = self.configuration_states[..count].last()
                    && self
                        .state
                        .is_none_or(|last| last.line > line || last.line < known.line)
                {
                    self.state = Some(*known);
                }

                let settled = self.settled_line_before(line);
                self.follow(settled, LineState::configuration(), line)
            }

            CodeLanguage::Gcode => {
                let settled = self.settled_line_before(line);

                self.follow(settled, LineState::FILE, line)
            }
        };

        self.state = Some(KnownState { line, state });
        state
    }

    fn follow(&self, from: usize, state: LineState, until: usize) -> LineState {
        let known = self
            .state
            .filter(|known| (from..=until).contains(&known.line))
            .unwrap_or(KnownState { line: from, state });

        let text = self.manuscript.text();
        let mut state = known.state;
        let mut start = known.line;

        while start < until {
            let end = text
                .end_with_the_break((start + LOOKED_BACK_AT_ONCE).min(until))
                .min(until);

            state = text
                .read(start..end)
                .split_inclusive(|byte| *byte == b'\n')
                .fold(state, |state, line| state.after(line.trim_ascii_end()));
            start = end;
        }

        state
    }

    fn settled_line_before(&self, line: usize) -> usize {
        let text = self.manuscript.text();
        let furthest = line.saturating_sub(LOOKED_BACK_AT_MOST);
        let known = self
            .state
            .map(|known| known.line)
            .filter(|known| *known <= line)
            .unwrap_or_default();

        let mut end = line;

        while end > furthest && end > known {
            let start = text
                .start_of_the_line_with(end.saturating_sub(LOOKED_BACK_AT_ONCE))
                .max(furthest)
                .max(known);
            let written = text.read(start..end);
            let mut place = end;

            for line in written.split_inclusive(|byte| *byte == b'\n').rev() {
                if self.language() == CodeLanguage::Configuration {
                    if line.first().is_some_and(|first| {
                        first.is_ascii()
                            && !first.is_ascii_whitespace()
                            && !matches!(first, b';' | b'#')
                    }) {
                        return place - line.len();
                    }
                } else if LineState::is_settled_by(line) {
                    return place;
                }

                place -= line.len();
            }

            end = start;
        }

        end
    }

    pub(super) fn forget_the_state_after(&mut self, place: usize) {
        self.state = self.state.filter(|known| known.line <= place);

        let count = self
            .configuration_states
            .partition_point(|known| known.line <= place);

        self.configuration_states.truncate(count);
    }

    fn window(&self) -> Range<usize> {
        let text = self.manuscript.text();
        let head = self.manuscript.caret().head();

        text.start_of_the_line_with(head)
            .max(head.saturating_sub(LONGEST_COMPOSED_IN))
            ..text
                .end_of_the_line_with(head)
                .min(head + LONGEST_COMPOSED_IN)
    }

    pub fn input_window(&self) -> InputWindow {
        let window = self.window();
        let written = self.manuscript.text().read(window.clone());
        let caret = self.manuscript.caret();

        let units = |range: Range<usize>| {
            let unit = |place: usize| {
                let place = place.clamp(window.start, window.end);

                units_in(&written[..place - window.start])
            };

            unit(range.start)..unit(range.end)
        };

        InputWindow {
            text: one_sign_for_an_unreadable_byte(&written),
            selected: units(caret.range()),
            is_reversed: caret.head() < caret.anchor(),
            composed: self.composed.clone().map(units),
        }
    }

    fn in_the_text(&self, units: &Range<usize>) -> Range<usize> {
        let window = self.window();
        let written = self.manuscript.text().read(window.clone());

        let place = |unit: usize| window.start + byte_at_unit(&written, unit);

        place(units.start)..place(units.end.max(units.start))
    }

    fn replaced_by_the_input(&self, units: Option<Range<usize>>) -> Range<usize> {
        let selected = self.input_window().selected;

        units
            .filter(|units| *units != selected || self.composed.is_some())
            .map(|units| self.in_the_text(&units))
            .or_else(|| self.composed.clone())
            .unwrap_or_else(|| self.manuscript.caret().range())
    }

    pub fn input(&mut self, units: Option<Range<usize>>, text: &str) {
        let replaced = self.replaced_by_the_input(units);

        self.composed = None;
        self.put_text(replaced, text);
    }

    pub fn compose(
        &mut self,
        units: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) {
        if !self.is_open() {
            return;
        }

        let replaced = self.replaced_by_the_input(units);
        let written = text.replace(['\r', '\n'], " ");
        let start = replaced.start;

        let within = |unit: usize| start + byte_after(&written, unit);
        let caret = selected.map_or(Caret::at(start + written.len()), |selected| {
            Caret::selecting(within(selected.start), within(selected.end))
        });

        self.manuscript.swap(
            Swap {
                range: replaced,
                text: Text::from(written.as_bytes()),
            },
            Hand::Composes,
            caret,
        );
        self.has_changed();
        self.composed = (!written.is_empty()).then_some(start..start + written.len());
        self.show_the_caret();

        if self.room == EditorRoom::Phone && is_a_part_of_a_name(&written) {
            self.suggest(false);
        }
    }

    pub fn compose_no_more(&mut self) {
        self.composed = None;
        self.manuscript.end_the_group();
    }
}

fn is_a_part_of_a_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn units_in(bytes: &[u8]) -> usize {
    bytes
        .utf8_chunks()
        .map(|chunk| chunk.valid().encode_utf16().count() + chunk.invalid().len())
        .sum()
}

fn byte_at_unit(bytes: &[u8], unit: usize) -> usize {
    let mut left = unit;
    let mut start = 0;

    for chunk in bytes.utf8_chunks() {
        let units = chunk.valid().encode_utf16().count();

        if left < units {
            return start + byte_after(chunk.valid(), left);
        }

        left -= units;
        start += chunk.valid().len();

        if left < chunk.invalid().len() {
            return start + left;
        }

        left -= chunk.invalid().len();
        start += chunk.invalid().len();
    }

    bytes.len()
}

fn one_sign_for_an_unreadable_byte(bytes: &[u8]) -> String {
    bytes
        .utf8_chunks()
        .flat_map(|chunk| {
            chunk.valid().chars().chain(std::iter::repeat_n(
                char::REPLACEMENT_CHARACTER,
                chunk.invalid().len(),
            ))
        })
        .collect()
}
