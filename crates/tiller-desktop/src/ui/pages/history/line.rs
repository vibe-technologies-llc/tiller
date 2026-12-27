use gpui::{AnyElement, Div, IntoElement, div, prelude::*, px};
use tiller_client::PrintRow;

use crate::ui::{fonts::EvenFigures as _, skin::Skin};

pub const ROW: f32 = 68.0;
pub const NARROW_ROW: f32 = 80.0;

const OUTCOME: f32 = 140.0;
const WHEN: f32 = 132.0;
const LONG: f32 = 104.0;
const LENGTH: f32 = 88.0;
const WEIGHT: f32 = 92.0;
const GAP: f32 = 12.0;

pub fn print_line(
    row: &PrintRow,
    picture: impl IntoElement,
    is_narrow: bool,
    skin: Skin,
) -> AnyElement {
    let outcome = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.0))
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(
            div()
                .flex_none()
                .size(px(8.0))
                .rounded_full()
                .bg(skin.tone(row.tone)),
        )
        .child(row.outcome);
    let when = div()
        .flex_none()
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(row.when.clone());
    let name = div().w_full().truncate().child(row.name.clone());

    let line = div()
        .flex()
        .items_center()
        .size_full()
        .gap(px(GAP))
        .px(px(16.0))
        .whitespace_nowrap();

    if is_narrow {
        let numbers = (!row.is_under_way).then(|| {
            div()
                .flex()
                .gap(px(GAP))
                .even_figures()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .children([&row.how_long, &row.length, &row.weight].map(String::clone))
        });

        return line
            .child(div().flex_none().size(px(56.0)).child(picture))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(div().flex().gap(px(GAP)).child(outcome).child(when))
                    .children(numbers),
            )
            .into_any_element();
    }

    let folder = (!row.folder.is_empty()).then(|| {
        div()
            .w_full()
            .truncate()
            .text_size(px(12.0))
            .line_height(px(18.0))
            .text_color(skin.muted)
            .child(row.folder.clone())
    });

    line.child(div().flex_none().size(px(44.0)).child(picture))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(name)
                .children(folder),
        )
        .child(outcome.w(px(OUTCOME)))
        .child(when.w(px(WHEN)))
        .child(number(LONG).child(row.how_long.clone()))
        .child(number(LENGTH).child(row.length.clone()))
        .child(number(WEIGHT).child(row.weight.clone()))
        .into_any_element()
}

pub fn headings(skin: Skin) -> impl IntoElement {
    let [print, outcome, when, long, length, weight] = PrintRow::HEADINGS;
    let ends = |width: f32| div().flex_none().w(px(width)).text_right();

    div()
        .flex()
        .items_center()
        .h(px(36.0))
        .gap(px(GAP))
        .px(px(16.0))
        .text_size(px(12.0))
        .text_color(skin.muted)
        .whitespace_nowrap()
        .child(div().flex_1().min_w_0().child(print))
        .child(div().flex_none().w(px(OUTCOME)).child(outcome))
        .child(div().flex_none().w(px(WHEN)).child(when))
        .child(ends(LONG).child(long))
        .child(ends(LENGTH).child(length))
        .child(ends(WEIGHT).child(weight))
}

fn number(width: f32) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .text_right()
        .even_figures()
        .text_size(px(13.0))
}
