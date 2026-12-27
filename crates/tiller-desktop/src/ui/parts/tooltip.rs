use gpui::{
    AnyElement, AnyView, App, Context, IntoElement, Render, SharedString, Window, anchored,
    deferred, div, prelude::*, px,
};

use crate::ui::{fonts::SANS, skin::Skin};

const WIDEST: f32 = 280.0;
const ABOVE_EVERYTHING: usize = 40;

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

        bubble(self.words.clone(), skin).when_some(self.keys.clone(), |bubble, keys| {
            bubble.child(div().text_color(skin.muted).child(keys))
        })
    }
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
