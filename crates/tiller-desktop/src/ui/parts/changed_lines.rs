use std::sync::Arc;

use gpui::{
    Context, FocusHandle, FontWeight, IntoElement, ListHorizontalSizingBehavior, Pixels, Render,
    Rgba, Role, SharedString, Stateful, UniformListScrollHandle, Window, div, point, prelude::*,
    px, uniform_list,
};
use tiller_client::{LineKind, ShownLine};

use crate::ui::{
    fonts::MONO,
    keys::{self, CHANGED_LINES},
    parts::{scroll::Scrollbar, sight::KeepsInSight as _},
    skin::Skin,
};

const ROW: f32 = 20.0;
const PADDING: f32 = 6.0;
const TALLEST: f32 = 360.0;
const NUMBER: f32 = 44.0;
const SIGN: f32 = 24.0;
const SIDEWAYS: f32 = 40.0;
const TINT: f32 = 0.14;
const EVERYTHING: Pixels = px(1_000_000.0);

pub struct ChangedLines {
    label: SharedString,
    lines: Arc<[ShownLine]>,
    widest: usize,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl ChangedLines {
    pub fn new(
        label: impl Into<SharedString>,
        lines: Arc<[ShownLine]>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            widest: widest_of(&lines),
            lines,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn show(&mut self, lines: &Arc<[ShownLine]>, cx: &mut Context<Self>) {
        if self.lines != *lines {
            self.widest = widest_of(lines);
            self.lines = Arc::clone(lines);
            cx.notify();
        }
    }

    fn move_by(&mut self, across: f32, down: Pixels, cx: &mut Context<Self>) {
        let handle = self.scroll.0.borrow().base_handle.clone();
        let (at, furthest) = (handle.offset(), handle.max_offset());

        handle.set_offset(point(
            (at.x - px(across)).clamp(-furthest.x, px(0.0)),
            (at.y - down).clamp(-furthest.y, px(0.0)),
        ));
        cx.notify();
    }

    fn height(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let all = self.lines.len() as f32 * ROW;

        (all + 2.0 * PADDING + 2.0).min(TALLEST)
    }
}

fn widest_of(lines: &[ShownLine]) -> usize {
    lines
        .iter()
        .enumerate()
        .max_by_key(|(_, line)| line.text.chars().count())
        .map_or(0, |(index, _)| index)
}

fn drawn(index: usize, line: &ShownLine, skin: Skin) -> Stateful<gpui::Div> {
    let ink = match line.kind {
        LineKind::Added => Some(skin.good),
        LineKind::Removed => Some(skin.danger),
        LineKind::Kept | LineKind::LeftOut => None,
    };
    let selector = line.in_words();

    div()
        .id(index)
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(line.in_words())
        .aria_position_in_set(index + 1)
        .flex()
        .h(px(ROW))
        .min_w_full()
        .pr(px(16.0))
        .whitespace_nowrap()
        .when_some(ink, |row, ink| row.bg(Rgba { a: TINT, ..ink }))
        .child(
            div()
                .flex_none()
                .w(px(NUMBER))
                .text_right()
                .text_color(skin.muted)
                .child(line.number.clone()),
        )
        .child(
            div()
                .flex_none()
                .w(px(SIGN))
                .text_center()
                .font_weight(FontWeight::BOLD)
                .text_color(ink.unwrap_or(skin.muted))
                .child(line.kind.sign()),
        )
        .child(div().flex_none().child(line.text.clone()))
}

impl Render for ChangedLines {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let lines = Arc::clone(&self.lines);
        let page = px(self.height() - ROW);
        let handle = self.scroll.0.borrow().base_handle.clone();

        let rows = uniform_list("lines", lines.len(), move |range, _, _| {
            range
                .map(|index| drawn(index, &lines[index], skin))
                .collect::<Vec<_>>()
        })
        .with_width_from_item(Some(self.widest))
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .track_scroll(&self.scroll)
        .py(px(PADDING))
        .size_full();

        div()
            .id("changed lines")
            .keeps_in_sight(&self.focus)
            .key_context(CHANGED_LINES)
            .role(Role::List)
            .aria_label(self.label.clone())
            .relative()
            .w_full()
            .h(px(self.height()))
            .overflow_hidden()
            .rounded(px(10.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.ground)
            .font_family(MONO)
            .text_size(px(13.0))
            .line_height(px(ROW))
            .when(is_reached_by_keyboard, |lines| skin.ring(lines))
            .on_action(cx.listener(|lines, _: &keys::Previous, _, cx| {
                lines.move_by(0.0, px(-ROW), cx);
            }))
            .on_action(cx.listener(|lines, _: &keys::Next, _, cx| lines.move_by(0.0, px(ROW), cx)))
            .on_action(cx.listener(move |lines, _: &keys::PreviousPage, _, cx| {
                lines.move_by(0.0, -page, cx);
            }))
            .on_action(cx.listener(move |lines, _: &keys::NextPage, _, cx| {
                lines.move_by(0.0, page, cx);
            }))
            .on_action(cx.listener(|lines, _: &keys::First, _, cx| {
                lines.move_by(0.0, -EVERYTHING, cx);
            }))
            .on_action(cx.listener(|lines, _: &keys::Last, _, cx| {
                lines.move_by(0.0, EVERYTHING, cx);
            }))
            .on_action(cx.listener(|lines, _: &keys::Left, _, cx| {
                lines.move_by(-SIDEWAYS, px(0.0), cx);
            }))
            .on_action(cx.listener(|lines, _: &keys::Right, _, cx| {
                lines.move_by(SIDEWAYS, px(0.0), cx);
            }))
            .child(rows)
            .child(Scrollbar::new("lines-scrollbar", &handle))
    }
}
