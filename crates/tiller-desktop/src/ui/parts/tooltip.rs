use gpui::{
    Anchor, AnyElement, AnyView, App, Context, IntoElement, Render, SharedString, Window, anchored,
    deferred, div, prelude::*, px,
};

use crate::ui::{fonts::SANS, skin::Skin};

const WIDEST: f32 = 280.0;
const ABOVE_EVERYTHING: usize = 40;
const FROM_A_HEADER_BUTTON_TO_UNDER_THE_HEADER: f32 = 22.0;

pub struct Tooltip {
    words: SharedString,
    keys: Option<SharedString>,
}

impl Tooltip {
    pub fn build(
        words: impl Into<SharedString>,
        keys: Option<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView {
        let words = words.into();

        move |_, cx| {
            let (words, keys) = (words.clone(), keys.clone());

            cx.new(|_| Self { words, keys }).into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        bubble_with_keys(self.words.clone(), self.keys.clone(), skin)
    }
}

pub fn below_the_header(words: SharedString, keys: Option<SharedString>, skin: Skin) -> AnyElement {
    let bubble = anchored()
        .anchor(Anchor::TopRight)
        .snap_to_window_with_margin(px(8.0))
        .child(bubble_with_keys(words, keys, skin).debug_selector(|| "told-below".to_owned()));

    div()
        .absolute()
        .top_full()
        .right_0()
        .pt(px(FROM_A_HEADER_BUTTON_TO_UNDER_THE_HEADER))
        .child(deferred(bubble).with_priority(ABOVE_EVERYTHING))
        .into_any_element()
}

pub fn reason_below(words: SharedString, skin: Skin) -> AnyElement {
    let bubble = anchored()
        .snap_to_window_with_margin(px(8.0))
        .child(bubble(words, skin));

    div()
        .absolute()
        .top_full()
        .left_0()
        .pt(px(8.0))
        .child(deferred(bubble).with_priority(ABOVE_EVERYTHING))
        .into_any_element()
}

fn bubble_with_keys(words: SharedString, keys: Option<SharedString>, skin: Skin) -> gpui::Div {
    bubble(words, skin).when_some(keys, |bubble, keys| {
        bubble.child(div().text_color(skin.muted).child(keys))
    })
}

fn bubble(words: SharedString, skin: Skin) -> gpui::Div {
    div()
        .flex()
        .gap(px(12.0))
        .max_w(px(WIDEST))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .bg(skin.raised)
        .text_color(skin.text)
        .font_family(SANS)
        .font_weight(gpui::FontWeight::NORMAL)
        .text_size(px(13.0))
        .line_height(px(18.0))
        .child(div().min_w_0().child(words))
}
