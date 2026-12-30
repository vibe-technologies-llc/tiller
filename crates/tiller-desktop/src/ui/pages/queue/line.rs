use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, IntoElement, Role, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use tiller_client::{Icon, QueueDeed, QueueRow, Tone};

use crate::ui::{
    fonts::EvenFigures as _,
    parts::{icon::Glyph, tooltip::Tooltip},
    skin::Skin,
};

pub const ROW: f32 = 68.0;
pub const NARROW_ROW: f32 = 76.0;
pub const GAP: f32 = 12.0;
pub const GRIP: f32 = 24.0;
pub const DEEDS: f32 = 36.0;
pub const EDGE: f32 = 8.0;

const PICTURE: f32 = 52.0;
const NARROW_PICTURE: f32 = 56.0;
const COUNT: f32 = 112.0;
const TIME: f32 = 120.0;
const FILAMENT: f32 = 84.0;
const ENDS: f32 = 128.0;

pub type Refusals = [Option<String>; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Narrow,
    Usual,
    Wide,
}

pub fn queue_line(
    row: &QueueRow,
    picture: impl IntoElement,
    room: Room,
    [less, more]: &Refusals,
    on_count: impl Fn(QueueDeed, &mut Window, &mut App) + Clone + 'static,
    skin: Skin,
) -> AnyElement {
    let is_narrow = room == Room::Narrow;
    let side = if is_narrow { NARROW_PICTURE } else { PICTURE };

    let count = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .w(px(COUNT))
        .child(count_button(
            QueueDeed::OneLess,
            row,
            less.as_ref(),
            on_count.clone(),
            skin,
        ))
        .child(format!("×{}", row.count))
        .child(count_button(
            QueueDeed::OneMore,
            row,
            more.as_ref(),
            on_count,
            skin,
        ));
    let time = cell(TIME, skin)
        .child(row.time.clone())
        .children(row.time_each.as_ref().map(|each| {
            div()
                .text_size(px(12.0))
                .line_height(px(17.0))
                .child(format!("{each} each"))
        }));

    div()
        .flex()
        .flex_1()
        .items_center()
        .min_w_0()
        .h_full()
        .gap(px(GAP))
        .whitespace_nowrap()
        .child(grip(row.is_being_started, skin))
        .child(div().flex_none().size(px(side)).child(picture))
        .child(name(row, is_narrow, skin))
        .when(!is_narrow, |line| line.child(count).child(time))
        .when(room == Room::Wide, |line| {
            line.child(cell(FILAMENT, skin).child(row.filament.clone()))
        })
        .when(!is_narrow, |line| {
            line.child(cell(ENDS, skin).child(row.ends.clone()))
        })
        .into_any_element()
}

pub fn headings(room: Room, skin: Skin) -> impl IntoElement {
    let heading = |words: &'static str, width: f32| cell(width, skin).child(words);

    div()
        .flex()
        .items_center()
        .h(px(36.0))
        .gap(px(GAP))
        .pl(px(EDGE + GRIP + GAP))
        .pr(px(EDGE + DEEDS + GAP))
        .text_size(px(12.0))
        .text_color(skin.muted)
        .whitespace_nowrap()
        .child(div().flex_1().min_w_0().child("Print"))
        .child(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w(px(COUNT))
                .child("Times"),
        )
        .child(heading("Takes", TIME).text_size(px(12.0)))
        .when(room == Room::Wide, |line| {
            line.child(heading("Filament", FILAMENT).text_size(px(12.0)))
        })
        .child(heading("Done", ENDS).text_size(px(12.0)))
}

fn grip(is_held: bool, skin: Skin) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(GRIP))
        .h_full()
        .when(!is_held, |grip| {
            grip.cursor_grab()
                .child(Glyph::new(Icon::Grip).colour(skin.muted))
        })
}

fn name(row: &QueueRow, is_narrow: bool, skin: Skin) -> Div {
    let small = || {
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .w_full()
            .text_size(px(12.0))
            .line_height(px(17.0))
            .text_color(skin.muted)
    };
    let tone = if row.is_being_started {
        Tone::Good
    } else {
        Tone::Quiet
    };

    let place = row.place();
    let note = row.note.map(|_| {
        small()
            .child(
                div()
                    .flex_none()
                    .size(px(8.0))
                    .rounded_full()
                    .bg(skin.tone(tone)),
            )
            .child(div().truncate().child(place.clone()))
    });
    let folder = (row.note.is_none() && !place.is_empty())
        .then(|| small().child(div().truncate().child(place.clone())));
    let in_short = (is_narrow && !row.in_short.is_empty()).then(|| {
        small()
            .even_figures()
            .child(div().truncate().child(row.in_short.clone()))
    });

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .w_full()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(row.name.clone()),
        )
        .children(note)
        .children(folder)
        .children(in_short)
}

fn cell(width: f32, skin: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_end()
        .w(px(width))
        .even_figures()
        .text_size(px(13.0))
        .line_height(px(18.0))
        .text_color(skin.muted)
}

fn count_button(
    deed: QueueDeed,
    row: &QueueRow,
    refused: Option<&String>,
    on_count: impl Fn(QueueDeed, &mut Window, &mut App) + 'static,
    skin: Skin,
) -> Stateful<Div> {
    let label = format!("{} of {}", deed.label(), row.name);
    let told: SharedString =
        refused.map_or_else(|| deed.label().into(), |reason| reason.clone().into());
    let selector = label.clone();
    let ink = if refused.is_some() {
        skin.border
    } else {
        skin.text
    };

    small_button(deed.label(), label, skin)
        .debug_selector(|| selector)
        .tooltip(Tooltip::build(told, None))
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            on_count(deed, window, cx);
        })
        .child(Glyph::new(deed.icon()).colour(ink))
}

pub fn small_button(id: &'static str, label: String, skin: Skin) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(DEEDS))
        .rounded(px(10.0))
        .cursor_pointer()
        .hover(move |button| button.bg(skin.pressed()))
}
