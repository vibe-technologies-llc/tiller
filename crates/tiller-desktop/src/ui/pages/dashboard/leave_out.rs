use gpui::{
    AnyElement, Context, Div, Entity, FocusHandle, IntoElement, Render, Role, ScrollHandle,
    SharedString, Stateful, Window, div, prelude::*, px,
};
use tiller_client::{PartList, PartRow};

use super::fold;
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            scroll::Scrollbar,
            sight::ScrollsToTheFocus,
        },
        skin::Skin,
    },
};

const TALLEST_LIST: f32 = 320.0;

pub struct LeaveOut {
    controls: Controls,
    list: Watch<Option<PartList>>,
    is_open: bool,
    parts: Vec<Part>,
    summary: FocusHandle,
    scroll: ScrollHandle,
}

struct Part {
    name: String,
    leave_out: Option<Entity<ActionButton>>,
    inside: FocusHandle,
}

impl LeaveOut {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        cx.observe_self(Self::close_without_a_list).detach();

        Self {
            list: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                PartList::of(session.known().printer)
            }),
            controls,
            is_open: false,
            parts: Vec::new(),
            summary: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn has_a_list(&self) -> bool {
        self.list.get().is_some()
    }

    fn close_without_a_list(&mut self, _: &mut Context<Self>) {
        if !self.has_a_list() {
            self.is_open = false;
            self.parts.clear();
        }
    }

    fn turn_over(&mut self, cx: &mut Context<Self>) {
        self.is_open = !self.is_open;
        self.parts.clear();
        cx.notify();
    }

    fn follow(&mut self, rows: &[PartRow], window: &mut Window, cx: &mut Context<Self>) {
        let mut kept = std::mem::take(&mut self.parts);

        for row in rows {
            let known = kept.iter().position(|part| part.name == row.name);
            let mut part = match known {
                Some(place) => kept.swap_remove(place),
                None => Part {
                    name: row.name.clone(),
                    leave_out: None,
                    inside: cx.focus_handle(),
                },
            };

            if row.is_left_out {
                let had_a_button = part.leave_out.take().is_some();

                if had_a_button && part.inside.contains_focused(window, cx) {
                    window.focus(&self.summary, cx);
                }
            } else if part.leave_out.is_none() {
                part.leave_out = Some(self.button(row, cx));
            }

            self.parts.push(part);
        }
    }

    fn button(&self, row: &PartRow, cx: &mut Context<Self>) -> Entity<ActionButton> {
        let (controls, action) = (self.controls.clone(), row.leave_out.clone());
        let (label, spoken) = (row.leave_out.label(), row.spoken.clone());

        cx.new(|cx| ActionButton::new(controls, action, Look::Bare, cx).named(label, spoken))
    }

    fn rows(&mut self, list: &PartList, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.follow(&list.rows, window, cx);

        let skin = Skin::of(cx);
        let rows = list.rows.iter().zip(&self.parts).map(|(row, part)| {
            let leave_out = part.leave_out.clone().map(IntoElement::into_any_element);

            part_line(row, leave_out, skin).track_focus(&part.inside)
        });

        div()
            .relative()
            .child(ScrollsToTheFocus::new(
                &self.scroll,
                div()
                    .id("parts")
                    .debug_selector(|| "parts".to_owned())
                    .role(Role::List)
                    .aria_label(list.heading)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .max_h(px(TALLEST_LIST))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows),
            ))
            .child(Scrollbar::new("parts-scrollbar", &self.scroll))
            .into_any_element()
    }
}

pub fn part_line(row: &PartRow, leave_out: Option<AnyElement>, skin: Skin) -> Stateful<Div> {
    let spoken = match row.state {
        Some(state) => format!("{}, {state}", row.name),
        None => row.name.clone(),
    };
    let selector = spoken.clone();
    let about = div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .when(row.is_left_out, |name| name.text_color(skin.muted))
                .child(row.name.clone()),
        )
        .children(row.state.map(|state| {
            div()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(skin.muted)
                .child(state)
        }));

    div()
        .id(SharedString::from(row.name.clone()))
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(spoken)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .min_h(px(48.0))
        .px(px(12.0))
        .py(px(2.0))
        .rounded(px(10.0))
        .when(row.is_current, |line| line.bg(skin.raised))
        .child(about)
        .children(leave_out.map(|button| div().flex_none().child(button)))
}

impl Render for LeaveOut {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(list) = self.list.get().clone() else {
            return div();
        };

        let view = cx.entity();
        let summary = Button::new("summary", list.summary.clone())
            .expanded(self.is_open)
            .focus(&self.summary)
            .on_press(move |_, cx| view.update(cx, Self::turn_over));
        let rows = self.is_open.then(|| self.rows(&list, window, cx));

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(fold(summary))
            .children(rows)
    }
}
