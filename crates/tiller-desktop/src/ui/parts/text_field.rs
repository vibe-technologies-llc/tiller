mod line;

use std::{ops::Range, time::Duration};

use gpui::{
    Action, App, Bounds, ClipboardItem, Context, CursorStyle, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, FontFeatures, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    Render, Role, ShapedLine, SharedString, Stateful, Task, UTF16Selection, Window, div, point,
    prelude::*, px,
};
use tiller_client::CommandLine;

use self::line::Line;
use crate::ui::{
    fonts::{EvenFigures as _, MONO},
    keys::{self, TEXT_FIELD},
    parts::{
        edit::{Anchor, Edit, Motion, Removal},
        sight::KeepsInSight as _,
    },
    skin::Skin,
};

const BLINK: Duration = Duration::from_millis(530);
const MASK: &str = "•";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed,
    Submitted,
    Left,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lettering {
    #[default]
    Words,
    Figures,
    FiguresInTheMiddle,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Letters {
    Shown,
    Masked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FirstPress {
    PlacesTheCaret,
    TakesTheWhole,
}

pub struct TextField {
    label: SharedString,
    placeholder: SharedString,
    lettering: Lettering,
    described: Option<SharedString>,
    is_fixed: bool,
    letters: Letters,
    first_press: FirstPress,
    edit: Edit,
    marked: Option<Range<usize>>,
    focus: FocusHandle,
    painted: Option<Painted>,
    scrolled_by: Pixels,
    is_dragging: bool,
    is_caret_lit: bool,
    blinking: Task<()>,
}

struct Painted {
    line: ShapedLine,
    bounds: Bounds<Pixels>,
    starts_at: Pixels,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    pub fn new(
        label: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_stop(true);

        cx.on_focus(&focus, window, |field, window, cx| {
            if window.last_input_was_keyboard() {
                field.edit.select_all();
            }

            field.touched(window, cx);
        })
        .detach();
        cx.on_blur(&focus, window, |field, window, cx| {
            field.touched(window, cx);
            cx.emit(TextFieldEvent::Left);
        })
        .detach();
        cx.observe_window_activation(window, Self::touched).detach();

        Self {
            label: label.into(),
            placeholder: placeholder.into(),
            lettering: Lettering::default(),
            described: None,
            is_fixed: false,
            letters: Letters::Shown,
            first_press: FirstPress::PlacesTheCaret,
            edit: Edit::default(),
            marked: None,
            focus,
            painted: None,
            scrolled_by: px(0.0),
            is_dragging: false,
            is_caret_lit: false,
            blinking: Task::ready(()),
        }
    }

    pub fn lettering(self, lettering: Lettering) -> Self {
        Self { lettering, ..self }
    }

    pub fn masked(self) -> Self {
        Self {
            letters: Letters::Masked,
            ..self
        }
    }

    pub fn taken_whole(self) -> Self {
        Self {
            first_press: FirstPress::TakesTheWhole,
            ..self
        }
    }

    fn is_masked(&self) -> bool {
        self.letters == Letters::Masked
    }

    fn shown(&self) -> SharedString {
        let content = self.edit.content();

        if self.is_masked() {
            MASK.repeat(content.chars().count()).into()
        } else {
            content.to_owned().into()
        }
    }

    fn as_shown(&self, index: usize) -> usize {
        if self.is_masked() {
            masked_index(self.edit.content(), index)
        } else {
            index
        }
    }

    fn as_typed(&self, shown: usize) -> usize {
        if self.is_masked() {
            unmasked_index(self.edit.content(), shown)
        } else {
            shown
        }
    }

    pub fn text(&self) -> &str {
        self.edit.content()
    }

    pub fn choose_all(&mut self, cx: &mut Context<Self>) {
        self.edit.select_all();
        cx.notify();
    }

    pub fn set_text(&mut self, text: String, cx: &mut Context<Self>) {
        if self.edit.content() != text {
            self.edit.set_content(text);
            self.marked = None;
            cx.notify();
        }
    }

    pub fn ask_for(
        &mut self,
        label: impl Into<SharedString>,
        example: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.label = label.into();
        self.placeholder = example.into();
        cx.notify();
    }

    pub fn cursor(&self) -> usize {
        self.edit.cursor()
    }

    pub fn write(&mut self, text: &str, cursor: usize, cx: &mut Context<Self>) {
        if self.edit.content() != text {
            self.set_text(text.to_owned(), cx);
            self.edit.move_to(cursor);
        }
    }

    pub fn describe(&mut self, words: Option<String>, cx: &mut Context<Self>) {
        let described = words.map(SharedString::from);

        if self.described != described {
            self.described = described;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn described(&self) -> Option<&str> {
        self.described.as_ref().map(AsRef::as_ref)
    }

    pub fn fix(&mut self, is_fixed: bool, cx: &mut Context<Self>) {
        if self.is_fixed != is_fixed {
            self.is_fixed = is_fixed;
            cx.notify();
        }
    }

    fn touched(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_caret_lit = self.focus.is_focused(window) && window.is_window_active();
        self.blinking = if self.is_caret_lit {
            Self::blink(cx)
        } else {
            Task::ready(())
        };

        cx.notify();
    }

    fn blink(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;

                let turned = this.update(cx, |field, cx| {
                    field.is_caret_lit = !field.is_caret_lit;
                    cx.notify();
                });

                if turned.is_err() {
                    return;
                }
            }
        })
    }

    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut Edit),
    ) {
        if self.is_fixed {
            return;
        }

        edit(&mut self.edit);
        self.marked = None;
        self.touched(window, cx);
        cx.emit(TextFieldEvent::Changed);
    }

    fn go(&mut self, motion: Motion, anchor: Anchor, window: &mut Window, cx: &mut Context<Self>) {
        let motion = match motion {
            Motion::WordLeft if self.is_masked() => Motion::Start,
            Motion::WordRight if self.is_masked() => Motion::End,
            motion => motion,
        };

        self.edit.go(motion, anchor);
        self.touched(window, cx);
    }

    fn remove_a_word(
        &mut self,
        removal: Removal,
        masked_reach: Motion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hides_its_words = self.is_masked();

        self.change(window, cx, |edit| {
            if !hides_its_words {
                edit.remove(removal);
                return;
            }

            if edit.selected().is_empty() {
                edit.go(masked_reach, Anchor::Extend);
            }

            edit.delete_selection();
        });
    }

    fn fit_to_paste(&self, text: &str) -> String {
        match self.lettering {
            Lettering::Code => CommandLine::in_one_line(text),

            Lettering::Words | Lettering::Figures | Lettering::FiguresInTheMiddle => {
                one_line(text.trim_end())
            }
        }
    }

    fn copy(&self, cx: &mut Context<Self>) -> bool {
        let selected = self.edit.selected();
        let is_something = !selected.is_empty() && !self.is_masked();

        if is_something {
            cx.write_to_clipboard(ClipboardItem::new_string(selected.to_owned()));
        }

        is_something
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let is_entered = !self.focus.is_focused(window);

        window.focus(&self.focus, cx);

        if is_entered && self.first_press == FirstPress::TakesTheWhole {
            self.edit.select_all();
            self.touched(window, cx);
            return;
        }

        let at = self.index_at(event.position);

        match event.click_count {
            0 | 1 if event.modifiers.shift => self.edit.select_to(at),
            0 | 1 => self.edit.move_to(at),
            2 if !self.is_masked() => self.edit.select(self.edit.word_at(at)),
            _ => self.edit.select_all(),
        }

        self.is_dragging = true;
        self.touched(window, cx);
    }

    fn drag(&mut self, to: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_dragging {
            self.edit.select_to(self.index_at(to));
            self.touched(window, cx);
        }
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        match &self.painted {
            Some(painted) if !self.edit.content().is_empty() => {
                let across = position.x - painted.bounds.left() - painted.starts_at;

                self.as_typed(painted.line.closest_index_for_x(across))
            }

            _ => 0,
        }
    }

    fn in_bytes(&self, range: &Range<usize>) -> Range<usize> {
        let content = self.edit.content();

        bytes_of(content, range.start)..bytes_of(content, range.end)
    }

    fn in_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let content = self.edit.content();

        units_of(content, range.start)..units_of(content, range.end)
    }

    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| self.in_bytes(&range))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.edit.selection())
    }
}

fn moving<A: Action>(
    motion: Motion,
    cx: &Context<TextField>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |field, _: &A, window, cx| field.go(motion, Anchor::Collapse, window, cx))
}

fn selecting<A: Action>(
    motion: Motion,
    cx: &Context<TextField>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |field, _: &A, window, cx| field.go(motion, Anchor::Extend, window, cx))
}

impl Render for TextField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let selector = self.label.to_string();

        div()
            .id("text")
            .debug_selector(|| selector)
            .keeps_in_sight(&self.focus)
            .key_context(TEXT_FIELD)
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .aria_value(self.shown())
            .aria_placeholder(self.placeholder.clone())
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .h_full()
            .cursor(CursorStyle::IBeam)
            .when(self.is_fixed, |field| {
                field.aria_disabled(true).text_color(skin.muted)
            })
            .when_some(self.described.clone(), Stateful::aria_description)
            .map(|field| match self.lettering {
                Lettering::Words => field,
                Lettering::Figures | Lettering::FiguresInTheMiddle => field.even_figures(),
                Lettering::Code => field
                    .font_family(MONO)
                    .font_features(FontFeatures::disable_ligatures()),
            })
            .on_action(moving::<keys::Left>(Motion::Left, cx))
            .on_action(moving::<keys::Right>(Motion::Right, cx))
            .on_action(moving::<keys::WordLeft>(Motion::WordLeft, cx))
            .on_action(moving::<keys::WordRight>(Motion::WordRight, cx))
            .on_action(moving::<keys::Start>(Motion::Start, cx))
            .on_action(moving::<keys::End>(Motion::End, cx))
            .on_action(selecting::<keys::SelectLeft>(Motion::Left, cx))
            .on_action(selecting::<keys::SelectRight>(Motion::Right, cx))
            .on_action(selecting::<keys::SelectWordLeft>(Motion::WordLeft, cx))
            .on_action(selecting::<keys::SelectWordRight>(Motion::WordRight, cx))
            .on_action(selecting::<keys::SelectToStart>(Motion::Start, cx))
            .on_action(selecting::<keys::SelectToEnd>(Motion::End, cx))
            .on_action(cx.listener(|field, _: &keys::SelectAll, window, cx| {
                field.edit.select_all();
                field.touched(window, cx);
            }))
            .on_action(cx.listener(|field, _: &keys::DeleteBack, window, cx| {
                field.change(window, cx, |edit| edit.remove(Removal::Backward));
            }))
            .on_action(cx.listener(|field, _: &keys::DeleteForward, window, cx| {
                field.change(window, cx, |edit| edit.remove(Removal::Forward));
            }))
            .on_action(cx.listener(|field, _: &keys::DeleteWordBack, window, cx| {
                field.remove_a_word(Removal::WordBackward, Motion::Start, window, cx);
            }))
            .on_action(
                cx.listener(|field, _: &keys::DeleteWordForward, window, cx| {
                    field.remove_a_word(Removal::WordForward, Motion::End, window, cx);
                }),
            )
            .on_action(cx.listener(|field, _: &keys::Copy, _, cx| {
                field.copy(cx);
            }))
            .on_action(cx.listener(|field, _: &keys::Cut, window, cx| {
                if field.copy(cx) {
                    field.change(window, cx, Edit::delete_selection);
                }
            }))
            .on_action(cx.listener(|field, _: &keys::Paste, window, cx| {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());

                if let Some(text) = pasted {
                    let text = field.fit_to_paste(&text);

                    field.change(window, cx, |edit| edit.paste(&text));
                }
            }))
            .on_action(cx.listener(|field, _: &keys::Undo, window, cx| {
                field.change(window, cx, |edit| {
                    edit.undo();
                });
            }))
            .on_action(cx.listener(|field, _: &keys::Redo, window, cx| {
                field.change(window, cx, |edit| {
                    edit.redo();
                });
            }))
            .on_action(cx.listener(|_, _: &keys::Submit, _, cx| {
                cx.emit(TextFieldEvent::Submitted);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .child(Line::of(cx.entity()))
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.is_masked() {
            return None;
        }

        let range = self.in_bytes(&range);

        adjusted.replace(self.in_utf16(&range));
        self.edit.content().get(range).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.in_utf16(&self.edit.selection()),
            reversed: self.edit.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|marked| self.in_utf16(marked))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
        self.edit.end_the_composing();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.target(range);
        let text = one_line(text);
        let is_composed = self.marked.is_some();

        self.change(window, cx, |edit| {
            if is_composed {
                edit.replace(target, &text);
                edit.end_the_composing();
            } else {
                edit.type_over(target, &text);
            }
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_fixed {
            return;
        }

        let target = self.target(range);
        let text = one_line(text);

        if self.marked.is_none() {
            self.edit.end_the_composing();
        }

        let placed = self.edit.replace(target, &text);

        self.marked = (!placed.is_empty()).then(|| placed.clone());

        if let Some(selected) = selected {
            let within = |unit| (placed.start + bytes_of(&text, unit)).min(placed.end);

            self.edit
                .select(within(selected.start)..within(selected.end));
        }

        self.touched(window, cx);
        cx.emit(TextFieldEvent::Changed);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let painted = self.painted.as_ref()?;
        let range = self.in_bytes(&range);
        let left = bounds.left() + painted.starts_at;

        Some(Bounds::from_corners(
            point(
                left + painted.line.x_for_index(self.as_shown(range.start)),
                bounds.top(),
            ),
            point(
                left + painted.line.x_for_index(self.as_shown(range.end)),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let painted = self.painted.as_ref()?;

        painted
            .bounds
            .contains(&point)
            .then(|| units_of(self.edit.content(), self.index_at(point)))
    }
}

fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

fn masked_index(text: &str, index: usize) -> usize {
    let before = text.char_indices().take_while(|(at, _)| *at < index);

    before.count() * MASK.len()
}

fn unmasked_index(text: &str, shown: usize) -> usize {
    text.char_indices()
        .nth(shown / MASK.len())
        .map_or(text.len(), |(at, _)| at)
}

fn bytes_of(text: &str, units: usize) -> usize {
    let mut counted = 0;

    text.char_indices()
        .find_map(|(at, character)| {
            let is_reached = counted >= units;

            counted += character.len_utf16();
            is_reached.then_some(at)
        })
        .unwrap_or(text.len())
}

fn units_of(text: &str, bytes: usize) -> usize {
    text.char_indices()
        .take_while(|(at, _)| *at < bytes)
        .map(|(_, character)| character.len_utf16())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_has_one_dot_for_each_character() {
        let text = "a\u{1f468}\u{e9}b";

        for (typed, dots) in [(0, 0), (1, 1), (5, 2), (7, 3), (8, 4)] {
            assert_eq!(masked_index(text, typed), dots * MASK.len());
            assert_eq!(unmasked_index(text, dots * MASK.len()), typed);
        }
    }

    #[test]
    fn places_are_converted_for_systems_that_count_in_utf_16() {
        let text = "a\u{1f468}\u{e9}b";

        for (bytes, units) in [(0, 0), (1, 1), (5, 3), (7, 4), (8, 5)] {
            assert_eq!(units_of(text, bytes), units);
            assert_eq!(bytes_of(text, units), bytes);
        }

        assert_eq!(bytes_of(text, 99), text.len());
    }
}
