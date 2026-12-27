use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Role,
    ScrollStrategy, SharedString, UniformListScrollHandle, Window, div, prelude::*, px,
    uniform_list,
};

use crate::ui::{
    keys::{self, LIST},
    parts::{scroll::Scrollbar, sight::KeepsInSight as _},
    skin::Skin,
};

const ROW: f32 = 48.0;
const PAGE: usize = 8;

type DrawRow = Rc<dyn Fn(usize, bool, &mut Window, &mut App) -> AnyElement>;

pub struct Chosen(pub usize);

pub struct List {
    label: SharedString,
    count: usize,
    selected: Option<usize>,
    draw_row: DrawRow,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<Chosen> for List {}

impl Focusable for List {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl List {
    pub fn new(
        label: impl Into<SharedString>,
        count: usize,
        draw_row: impl Fn(usize, bool, &mut Window, &mut App) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            count,
            selected: None,
            draw_row: Rc::new(draw_row),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(last) = self.count.checked_sub(1) else {
            return;
        };
        let index = index.min(last);

        self.selected = Some(index);
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn step(&mut self, forward: bool, by: usize, cx: &mut Context<Self>) {
        let next = match self.selected {
            None => 0,
            Some(at) if forward => at.saturating_add(by),
            Some(at) => at.saturating_sub(by),
        };

        self.select(next, cx);
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.select(index, cx);
        cx.emit(Chosen(index));
    }
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let selected = self.selected;
        let count = self.count;
        let draw_row = Rc::clone(&self.draw_row);
        let list = cx.entity();

        let rows = uniform_list("rows", count, move |range, window, cx| {
            range
                .map(|index| {
                    let is_selected = selected == Some(index);
                    let list = list.clone();

                    div()
                        .id(index)
                        .role(Role::ListItem)
                        .aria_position_in_set(index + 1)
                        .aria_size_of_set(count)
                        .aria_selected(is_selected)
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w_full()
                        .h(px(ROW))
                        .pl(px(8.0))
                        .pr(px(16.0))
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .when(is_selected, |row| row.bg(skin.raised))
                        .hover(|row| row.bg(skin.hover))
                        .on_click(move |_, window, cx| {
                            list.update(cx, |list, cx| {
                                window.focus(&list.focus, cx);
                                list.choose(index, cx);
                            });
                        })
                        .child(draw_row(index, is_selected, window, cx))
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        .size_full();

        let handle = self.scroll.0.borrow().base_handle.clone();

        div()
            .id("list")
            .keeps_in_sight(&self.focus)
            .key_context(LIST)
            .role(Role::List)
            .aria_label(self.label.clone())
            .relative()
            .size_full()
            .rounded(px(10.0))
            .when(is_reached_by_keyboard, |list| skin.ring(list))
            .on_action(cx.listener(|list, _: &keys::Previous, _, cx| list.step(false, 1, cx)))
            .on_action(cx.listener(|list, _: &keys::Next, _, cx| list.step(true, 1, cx)))
            .on_action(cx.listener(|list, _: &keys::PreviousPage, _, cx| {
                list.step(false, PAGE, cx);
            }))
            .on_action(cx.listener(|list, _: &keys::NextPage, _, cx| list.step(true, PAGE, cx)))
            .on_action(cx.listener(|list, _: &keys::First, _, cx| list.select(0, cx)))
            .on_action(cx.listener(|list, _: &keys::Last, _, cx| list.select(usize::MAX, cx)))
            .on_action(cx.listener(|list, _: &keys::Choose, _, cx| {
                if let Some(selected) = list.selected {
                    list.choose(selected, cx);
                }
            }))
            .child(rows)
            .child(Scrollbar::new("list-scrollbar", &handle))
    }
}
