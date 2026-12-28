use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable as _, FontWeight,
    IntoElement, Pixels, Render, Role, ScrollHandle, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use tiller_client::{Destination, PrinterElsewhere, Switcher, SwitcherAround, SwitcherRow, Topic};

use crate::{
    connection::{Connection, Feed, Heard},
    desk::Desk,
    ui::{
        keys::{self, SWITCHER},
        parts::{
            icon::Glyph,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const FIELD: f32 = 44.0;
const AROUND_THE_LIST: f32 = 300.0;
const LOWEST_LIST: f32 = 120.0;
const HIGHEST_LIST: f32 = 440.0;

pub type OnTake = Rc<dyn Fn(usize, &mut Window, &mut App)>;

pub struct Chose(pub Destination);

pub struct SwitcherDialog {
    desk: Entity<Desk>,
    connection: Entity<Connection>,
    here: Option<Destination>,
    state: Switcher,
    field: Entity<TextField>,
    scroll: ScrollHandle,
    _following: [Subscription; 3],
}

impl EventEmitter<Chose> for SwitcherDialog {}

impl SwitcherDialog {
    pub fn new(
        desk: &Entity<Desk>,
        connection: &Entity<Connection>,
        here: Option<Destination>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        connection.read(cx).read_for_the_switcher();

        let printers = printers_elsewhere(desk.read(cx));
        let state = connection.read(cx).read(|session| {
            Switcher::open(SwitcherAround {
                session,
                here: here.as_ref(),
                printers: &printers,
            })
        });
        let field = cx.new(|cx| TextField::new(Switcher::TITLE, Switcher::PLACEHOLDER, window, cx));

        let following = [
            cx.subscribe(connection, |dialog, _, Heard(changes), cx| {
                let is_news = [
                    Feed::Printer,
                    Feed::Lights,
                    Feed::Topic(Topic::Files),
                    Feed::Topic(Topic::Cameras),
                ]
                .iter()
                .any(|feed| feed.is_touched_by(changes));

                if is_news {
                    dialog.look_again(cx);
                }
            }),
            cx.observe(desk, |dialog, _, cx| dialog.look_again(cx)),
            cx.subscribe(&field, |dialog, _, event, cx| match event {
                TextFieldEvent::Changed => dialog.typed(cx),
                TextFieldEvent::Submitted => dialog.take(dialog.state.reached(), cx),
                TextFieldEvent::Left => {}
            }),
        ];

        let dialog = Self {
            desk: desk.clone(),
            connection: connection.clone(),
            here,
            state,
            field,
            scroll: ScrollHandle::new(),
            _following: following,
        };

        dialog.describe(cx);
        dialog
    }

    pub fn first_focus(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }

    #[cfg(test)]
    pub fn state(&self) -> &Switcher {
        &self.state
    }

    #[cfg(test)]
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    #[cfg(test)]
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    fn with_around<T>(&self, cx: &App, act: impl FnOnce(SwitcherAround<'_>) -> T) -> T {
        let printers = printers_elsewhere(self.desk.read(cx));

        self.connection.read(cx).read(|session| {
            act(SwitcherAround {
                session,
                here: self.here.as_ref(),
                printers: &printers,
            })
        })
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let mut state = self.state.clone();

        self.with_around(cx, |around| state.look(around));

        if state != self.state {
            self.state = state;
            self.moved(cx);
        }
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_owned();
        let mut state = self.state.clone();

        self.with_around(cx, |around| state.typed(&text, around));
        self.state = state;
        self.moved(cx);
    }

    fn step(&mut self, step: fn(&mut Switcher), cx: &mut Context<Self>) {
        step(&mut self.state);
        self.moved(cx);
    }

    fn moved(&mut self, cx: &mut Context<Self>) {
        reveal(&self.state, &self.scroll);
        self.describe(cx);
        cx.notify();
    }

    fn describe(&self, cx: &mut Context<Self>) {
        let count = self.state.in_words();
        let words = self
            .state
            .reached()
            .and_then(|reached| self.state.rows().get(reached))
            .map_or_else(|| count.clone(), |row| format!("{}. {count}", spoken(row)));

        self.field
            .update(cx, |field, cx| field.describe(Some(words), cx));
    }

    fn take(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let destination = index.and_then(|index| self.state.destination_of(index));

        if let Some(destination) = destination {
            cx.emit(Chose(destination.clone()));
        }
    }
}

impl Render for SwitcherDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let height = (window.viewport_size().height - px(AROUND_THE_LIST))
            .clamp(px(LOWEST_LIST), px(HIGHEST_LIST));
        let dialog = cx.entity();

        let on_take: OnTake = Rc::new(move |index, _, cx| {
            dialog.update(cx, |dialog, cx| dialog.take(Some(index), cx));
        });

        div()
            .key_context(SWITCHER)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .on_action(cx.listener(|dialog, _: &keys::Previous, _, cx| {
                dialog.step(Switcher::up, cx);
            }))
            .on_action(cx.listener(|dialog, _: &keys::Next, _, cx| {
                dialog.step(Switcher::down, cx);
            }))
            .on_action(cx.listener(|dialog, _: &keys::PreviousPage, _, cx| {
                dialog.step(Switcher::first, cx);
            }))
            .on_action(cx.listener(|dialog, _: &keys::NextPage, _, cx| {
                dialog.step(Switcher::last, cx);
            }))
            .child(field_box(skin).child(self.field.clone()))
            .child(places(&self.state, &self.scroll, height, &on_take, skin))
    }
}

pub fn field_box(skin: Skin) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .h(px(FIELD))
        .px(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.accent)
        .bg(skin.panel)
}

pub fn places(
    switcher: &Switcher,
    scroll: &ScrollHandle,
    height: Pixels,
    on_take: &OnTake,
    skin: Skin,
) -> impl IntoElement + use<> {
    let reached = switcher.reached();
    let count = switcher.rows().len();
    let mut children: Vec<AnyElement> = Vec::new();

    for (title, within) in switcher.groups() {
        children.push(heading(title, skin));

        for index in within {
            let row = &switcher.rows()[index];
            let on_take = Rc::clone(on_take);

            children.push(
                place(index, row, reached == Some(index), skin)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .on_click(move |_, window, cx| on_take(index, window, cx))
                    .into_any_element(),
            );
        }
    }

    let list = div()
        .id("places")
        .debug_selector(|| "places".to_owned())
        .role(Role::ListBox)
        .aria_label(Switcher::LIST)
        .flex()
        .flex_col()
        .max_h(height)
        .overflow_y_scroll()
        .track_scroll(scroll)
        .children(children);
    let nothing = switcher.nothing().map(|words| {
        div()
            .debug_selector(|| "nothing".to_owned())
            .px(px(12.0))
            .py(px(8.0))
            .text_color(skin.muted)
            .child(words)
    });
    let hints = Switcher::HINTS.map(|(key, deed)| {
        div()
            .flex()
            .gap(px(4.0))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(key))
            .child(deed)
    });
    let status = SharedString::from(switcher.in_words());

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(list)
        .children(nothing)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(16.0))
                .px(px(12.0))
                .text_size(px(12.0))
                .text_color(skin.muted)
                .children(hints),
        )
        .child(
            div()
                .id("places-count")
                .role(Role::Status)
                .aria_label(status),
        )
}

fn heading(title: &'static str, skin: Skin) -> AnyElement {
    div()
        .flex_none()
        .px(px(12.0))
        .pt(px(8.0))
        .pb(px(4.0))
        .text_size(px(12.0))
        .line_height(px(17.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(skin.muted)
        .child(title)
        .into_any_element()
}

fn place(
    index: usize,
    row: &SwitcherRow,
    is_reached: bool,
    skin: Skin,
) -> gpui::Stateful<gpui::Div> {
    let selector = selector_of(row);
    let detail = row.detail.clone().map(|detail| {
        div()
            .truncate()
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(skin.muted)
            .child(detail)
    });

    div()
        .id(("place", index))
        .debug_selector(|| selector)
        .role(Role::ListBoxOption)
        .aria_label(spoken(row))
        .aria_selected(is_reached)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.0))
        .min_h(px(FIELD))
        .px(px(12.0))
        .py(px(4.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(if is_reached {
            skin.accent
        } else {
            skin.clear()
        })
        .when(is_reached, |place| place.bg(skin.hover))
        .cursor_pointer()
        .hover(|place| place.bg(skin.hover))
        .child(Glyph::new(row.icon))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(row.title.clone()))
                .children(detail),
        )
        .child(
            div()
                .w(px(16.0))
                .text_color(skin.muted)
                .when(is_reached, |mark| mark.child("↵")),
        )
}

fn selector_of(row: &SwitcherRow) -> String {
    let kind = match row.destination {
        Destination::Toolpaths(_) => "toolpaths",
        _ => "place",
    };

    format!("{kind} {}", row.title)
}

fn spoken(row: &SwitcherRow) -> String {
    row.detail.as_ref().map_or_else(
        || row.title.clone(),
        |detail| format!("{}. {detail}", row.title),
    )
}

fn reveal(switcher: &Switcher, scroll: &ScrollHandle) {
    let child = switcher
        .reached()
        .map_or(0, |reached| child_of(&switcher.groups(), reached));

    scroll.scroll_to_item(child);
}

fn child_of(groups: &[(&str, std::ops::Range<usize>)], row: usize) -> usize {
    let headings = groups
        .iter()
        .filter(|(_, within)| within.start <= row)
        .count();

    if row == 0 { 0 } else { row + headings }
}

fn printers_elsewhere(desk: &Desk) -> Vec<PrinterElsewhere> {
    let here = desk.shown().filter(|_| !desk.overview());

    desk.printers()
        .iter()
        .filter(|printer| Some(*printer) != here)
        .map(|printer| PrinterElsewhere {
            key: printer.address.0.to_string(),
            name: printer.name.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_stands_below_the_headings_before_it_and_the_first_brings_its_heading() {
        let groups = [("Pages", 0..2), ("Files", 2..4)];

        assert_eq!([0, 1, 2, 3].map(|row| child_of(&groups, row)), [0, 2, 4, 5]);
    }
}
