use gpui::{AnyElement, IntoElement, Role, div, prelude::*, px, relative};
use tiller_client::{BedShape, HeightScale, PointReading};

use crate::ui::{
    fonts::EvenFigures as _,
    skin::{HeightColours, Skin},
};

pub const LINE_HEIGHT: f32 = 18.0;

pub fn legend(shape: &BedShape, colours: HeightColours, skin: Skin) -> AnyElement {
    let last = HeightScale::SHADES - 1;
    let shades = (0..=last).map(|shade| {
        div()
            .flex_1()
            .bg(colours.shade(shade))
            .when(shade == 0, |shade| shade.rounded_l(px(4.0)))
            .when(shade == last, |shade| shade.rounded_r(px(4.0)))
    });
    let marks = HeightScale::of(shape).marks().map(|mark| mark.label);

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().flex().h(px(12.0)).children(shades))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(12.0))
                .line_height(px(LINE_HEIGHT))
                .text_color(skin.muted)
                .children(marks),
        )
        .into_any_element()
}

pub fn readout(reading: &PointReading, is_to_the_left: bool, skin: Skin) -> AnyElement {
    div()
        .id("bed-reading")
        .debug_selector(|| "bed-reading".to_owned())
        .role(Role::Status)
        .aria_label(reading.in_words())
        .absolute()
        .top(px(8.0))
        .map(|readout| {
            if is_to_the_left {
                readout.left(px(8.0))
            } else {
                readout.right(px(8.0))
            }
        })
        .max_w(relative(0.48))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .bg(skin.raised)
        .text_size(px(12.0))
        .line_height(px(LINE_HEIGHT))
        .text_color(skin.muted)
        .child(reading.place.clone())
        .child(
            div()
                .even_figures()
                .text_size(px(15.0))
                .line_height(px(22.0))
                .text_color(skin.text)
                .child(reading.height.clone()),
        )
        .child(reading.raw.clone())
        .into_any_element()
}
