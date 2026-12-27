use gpui::{Entity, FontWeight, IntoElement, Role, div, prelude::*, px};
use tiller_client::ToSetUp;

use crate::{
    desk::Desk,
    ui::{
        fonts::MONO,
        parts::{
            button::Button,
            icon::{Glyph, Icon},
        },
        skin::Skin,
    },
};

const WIDEST_WORDS: f32 = 760.0;

pub fn what_is_missing(
    missing: &ToSetUp,
    desk: &Entity<Desk>,
    skin: Skin,
) -> impl IntoElement + use<> {
    let way = missing.is_done_in_the_setup.then(|| {
        let desk = desk.clone();

        div().flex().child(
            Button::new("set-up", "Set up Klipper")
                .on_press(move |_, cx| desk.update(cx, Desk::open_the_setup)),
        )
    });

    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(8.0))
        .max_w(px(WIDEST_WORDS))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(missing.title))
        .child(missing.words)
        .child(
            div()
                .p(px(8.0))
                .rounded(px(10.0))
                .bg(skin.ground)
                .font_family(MONO)
                .text_size(px(13.0))
                .child(missing.line),
        )
        .children(way);

    div()
        .id("what is missing")
        .debug_selector(|| "what is missing".to_owned())
        .role(Role::Status)
        .aria_label(format!("{}. {}", missing.title, missing.words))
        .flex()
        .items_start()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.warning)
        .bg(skin.panel)
        .child(Glyph::new(Icon::Warning).colour(skin.warning))
        .child(words)
}
