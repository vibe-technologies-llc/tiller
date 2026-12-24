use std::ops::Range;

use tiller_client::{CaretStep, InputWindow, Removal};

pub const PAD: usize = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    pub selected: Range<usize>,
    pub is_reversed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub replaced: Range<usize>,
    pub by: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meant {
    Write,
    Break,
    Remove(Removal),
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Go(CaretStep, bool),
    SelectAll,
    Chord(char, bool),
    Complete,
    Escape,
}

#[derive(Clone, Copy, Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Held {
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
    pub shift: bool,
}

impl Field {
    pub fn showing(window: &InputWindow, has_a_selection: bool) -> Self {
        let selected = if window.selected.is_empty() && has_a_selection {
            0..PAD
        } else {
            window.selected.start + PAD..window.selected.end + PAD
        };

        Self {
            text: format!("\n{}\n", window.text),
            selected,
            is_reversed: window.is_reversed,
        }
    }

    fn within_the_line(&self, units: &Range<usize>) -> Range<usize> {
        let last = units_in(&self.text).saturating_sub(2 * PAD);
        let within = |unit: usize| unit.saturating_sub(PAD).min(last);

        within(units.start)..within(units.end)
    }

    pub fn is_chosen_as_a_whole(&self, now: &str, selected: &Range<usize>) -> bool {
        now == self.text && *selected != self.selected && *selected == (0..units_in(now))
    }

    pub fn chosen_anew(&self, now: &Range<usize>) -> Option<Range<usize>> {
        (*now != self.selected).then(|| self.within_the_line(now))
    }

    pub fn change_to(&self, now: &str) -> Option<Change> {
        if self.text == now {
            return None;
        }

        let before: Vec<_> = self.text.encode_utf16().collect();
        let after: Vec<_> = now.encode_utf16().collect();

        let shortest = before.len().min(after.len());
        let most_ahead = shortest.min(self.selected.start.max(PAD));
        let ahead = in_common(before.iter().take(most_ahead), after.iter());

        let behind = in_common(
            before.iter().rev().take(shortest - ahead),
            after.iter().rev(),
        );

        Some(Change {
            replaced: ahead..before.len() - behind,
            by: String::from_utf16_lossy(&after[ahead..after.len() - behind]),
        })
    }

    pub fn composed_into(&self, now: &str, data: &str, caret: usize) -> Option<Change> {
        let before: Vec<_> = self.text.encode_utf16().collect();
        let after: Vec<_> = now.encode_utf16().collect();
        let composed: Vec<_> = data.encode_utf16().collect();

        let fits = |start: usize| {
            let end = start + composed.len();
            let replaced_end = (before.len() + end).checked_sub(after.len())?;

            let is_it = start <= replaced_end
                && after.get(start..end)? == composed
                && before.get(..start)? == &after[..start]
                && before.get(replaced_end..)? == &after[end..];

            is_it.then(|| Change {
                replaced: start..replaced_end,
                by: data.to_owned(),
            })
        };

        caret
            .checked_sub(composed.len())
            .and_then(fits)
            .or_else(|| (0..after.len()).find_map(fits))
    }

    pub fn removal_of_a_pad(&self, change: &Change) -> Option<Removal> {
        let is_only_a_pad = change.by.is_empty() && change.replaced.len() == PAD;
        let last = units_in(&self.text) - PAD;

        if !is_only_a_pad {
            None
        } else if change.replaced.start == 0 {
            Some(Removal::CharacterBefore)
        } else if change.replaced.start == last {
            Some(Removal::CharacterAfter)
        } else {
            None
        }
    }

    pub fn in_the_line(&self, change: Change) -> Change {
        Change {
            replaced: self.within_the_line(&change.replaced),
            by: change.by,
        }
    }
}

fn in_common<'a>(
    one: impl Iterator<Item = &'a u16>,
    other: impl Iterator<Item = &'a u16>,
) -> usize {
    one.zip(other)
        .take_while(|(one, other)| one == other)
        .count()
}

pub fn units_in(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn meant_by(input_type: &str) -> Option<Meant> {
    Some(match input_type {
        "insertText" | "insertReplacementText" | "insertFromDrop" | "insertFromYank" => {
            Meant::Write
        }

        "insertLineBreak" | "insertParagraph" => Meant::Break,
        "historyUndo" => Meant::Undo,
        "historyRedo" => Meant::Redo,

        "deleteContentBackward" => Meant::Remove(Removal::CharacterBefore),
        "deleteContentForward" => Meant::Remove(Removal::CharacterAfter),
        "deleteWordBackward" => Meant::Remove(Removal::WordBefore),
        "deleteWordForward" => Meant::Remove(Removal::WordAfter),

        "deleteSoftLineBackward" | "deleteHardLineBackward" => {
            Meant::Remove(Removal::ToTheLineStart)
        }

        "deleteSoftLineForward" | "deleteHardLineForward" => Meant::Remove(Removal::ToTheLineEnd),
        "deleteEntireSoftLine" => Meant::Remove(Removal::Line),
        _ => return None,
    })
}

pub fn stroke_of(key: &str, held: Held, is_a_mac: bool) -> Option<Stroke> {
    let commands = if is_a_mac { held.meta } else { held.ctrl };
    let by_words = if is_a_mac { held.alt } else { held.ctrl };
    let to_the_edge = is_a_mac && held.meta;
    let is_plain = !held.ctrl && !held.alt && !held.meta;

    let step = match key {
        "ArrowLeft" if to_the_edge => CaretStep::LineStart,
        "ArrowRight" if to_the_edge => CaretStep::LineEnd,
        "ArrowUp" if to_the_edge => CaretStep::TextStart,
        "ArrowDown" if to_the_edge => CaretStep::TextEnd,

        "ArrowLeft" if by_words => CaretStep::WordLeft,
        "ArrowRight" if by_words => CaretStep::WordRight,

        "Home" if commands => CaretStep::TextStart,
        "End" if commands => CaretStep::TextEnd,

        "ArrowLeft" if is_plain => CaretStep::Left,
        "ArrowRight" if is_plain => CaretStep::Right,
        "ArrowUp" if is_plain => CaretStep::Up,
        "ArrowDown" if is_plain => CaretStep::Down,
        "Home" if is_plain => CaretStep::LineStart,
        "End" if is_plain => CaretStep::LineEnd,
        "PageUp" if is_plain => CaretStep::PageUp,
        "PageDown" if is_plain => CaretStep::PageDown,

        "Tab" if is_plain && !held.shift => return Some(Stroke::Complete),
        "Escape" if is_plain && !held.shift => return Some(Stroke::Escape),

        _ => {
            let mut signs = key.chars();

            let sign = signs.next().filter(|_| signs.next().is_none())?;

            return match sign.to_ascii_lowercase() {
                _ if !commands || held.alt => None,
                'a' if !held.shift => Some(Stroke::SelectAll),
                'y' if !held.shift => Some(Stroke::Chord('z', true)),
                letter => Some(Stroke::Chord(letter, held.shift)),
            };
        }
    };

    Some(Stroke::Go(step, held.shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Held = Held {
        ctrl: false,
        alt: false,
        meta: false,
        shift: false,
    };

    fn field(text: &str, selected: Range<usize>) -> Field {
        Field::showing(
            &InputWindow {
                text: text.to_owned(),
                selected,
                ..InputWindow::default()
            },
            false,
        )
    }

    fn change(replaced: Range<usize>, by: &str) -> Change {
        Change {
            replaced,
            by: by.to_owned(),
        }
    }

    #[test]
    fn a_line_stands_between_two_breaks_so_that_removing_at_its_edges_is_told() {
        let at_the_start = field("G28", 0..0);
        let at_the_end = field("G28", 3..3);

        let before = at_the_start.change_to("G28\n").unwrap();
        let after = at_the_end.change_to("\nG28").unwrap();

        assert_eq!(at_the_start.text, "\nG28\n");
        assert_eq!(at_the_start.selected, 1..1);
        assert_eq!(
            at_the_start.removal_of_a_pad(&before),
            Some(Removal::CharacterBefore)
        );
        assert_eq!(
            at_the_end.removal_of_a_pad(&after),
            Some(Removal::CharacterAfter)
        );
    }

    #[test]
    fn a_selection_that_is_not_in_this_line_still_leaves_something_to_copy() {
        let window = InputWindow {
            text: "G28".to_owned(),
            ..InputWindow::default()
        };

        assert_eq!(Field::showing(&window, true).selected, 0..1);
        assert_eq!(Field::showing(&window, false).selected, 1..1);
    }

    #[test]
    fn what_a_keyboard_changed_by_itself_is_found_by_comparing() {
        let field = field("M104 S200", 7..7);

        let typed = field.change_to("\nM104 S2100\n").unwrap();
        let removed = field.change_to("\nM104 S00\n").unwrap();

        assert_eq!(field.in_the_line(typed), change(7..7, "1"));
        assert_eq!(field.in_the_line(removed), change(6..7, ""));
        assert_eq!(field.change_to("\nM104 S200\n"), None);
    }

    #[test]
    fn a_repeated_sign_is_added_where_the_caret_was() {
        let typed = field("aaa", 1..1).change_to("\naaaa\n").unwrap();

        assert_eq!(field("aaa", 1..1).in_the_line(typed), change(1..1, "a"));
    }

    #[test]
    fn a_word_that_is_composed_is_found_whether_it_is_new_or_was_there() {
        let new = field("M117 ", 5..5)
            .composed_into("\nM117 é\n", "é", 7)
            .unwrap();
        let taken_up = field("HELL", 4..4)
            .composed_into("\nHELLO\n", "HELLO", 6)
            .unwrap();
        let shorter = field("HELLO", 5..5)
            .composed_into("\nHELL\n", "HELL", 5)
            .unwrap();

        assert_eq!(new, change(6..6, "é"));
        assert_eq!(taken_up, change(1..5, "HELLO"));
        assert_eq!(shorter, change(1..6, "HELL"));
        assert_eq!(field("A", 0..0).composed_into("\nB\n", "C", 2), None);
    }

    #[test]
    fn a_place_the_keyboard_went_to_by_itself_is_told_from_the_one_we_set() {
        let field = field("G1 X10", 6..6);

        assert_eq!(field.chosen_anew(&(7..7)), None);
        assert_eq!(field.chosen_anew(&(3..4)), Some(2..3));
        assert_eq!(field.chosen_anew(&(0..99)), Some(0..6));
    }

    #[test]
    fn all_of_the_field_is_chosen_only_by_select_all() {
        let field = field("G28", 1..1);

        assert!(field.is_chosen_as_a_whole("\nG28\n", &(0..5)));
        assert!(!field.is_chosen_as_a_whole("\nG28\n", &(1..4)));
        assert!(!field.is_chosen_as_a_whole("\nG29\n", &(0..5)));
    }

    #[test]
    fn keys_move_the_caret_and_the_others_are_left_to_the_browser() {
        let shift = Held {
            shift: true,
            ..NOTHING
        };
        let ctrl = Held {
            ctrl: true,
            ..NOTHING
        };
        let command = Held {
            meta: true,
            ..NOTHING
        };
        let alt = Held {
            alt: true,
            ..NOTHING
        };

        assert_eq!(
            stroke_of("ArrowDown", shift, false),
            Some(Stroke::Go(CaretStep::Down, true))
        );
        assert_eq!(
            stroke_of("ArrowLeft", ctrl, false),
            Some(Stroke::Go(CaretStep::WordLeft, false))
        );
        assert_eq!(
            stroke_of("ArrowLeft", command, true),
            Some(Stroke::Go(CaretStep::LineStart, false))
        );
        assert_eq!(stroke_of("S", ctrl, false), Some(Stroke::Chord('s', false)));
        assert_eq!(stroke_of("y", ctrl, false), Some(Stroke::Chord('z', true)));
        assert_eq!(stroke_of("Tab", NOTHING, false), Some(Stroke::Complete));

        assert_eq!(stroke_of("ArrowLeft", alt, false), None);
        assert_eq!(stroke_of("Tab", shift, false), None);
        assert_eq!(stroke_of("Escape", shift, false), None);
        assert_eq!(stroke_of("g", NOTHING, false), None);
        assert_eq!(stroke_of("F5", NOTHING, false), None);
    }
}
