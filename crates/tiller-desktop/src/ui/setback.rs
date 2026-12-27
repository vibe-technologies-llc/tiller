use gpui::{App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px};

use crate::ui::{
    parts::icon::{Glyph, Icon},
    skin::Skin,
};

#[derive(IntoElement)]
pub struct Setback {
    icon: Icon,
    words: SharedString,
    advice: SharedString,
}

impl Setback {
    pub fn new(
        icon: Icon,
        words: impl Into<SharedString>,
        advice: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            words: words.into(),
            advice: advice.into(),
        }
    }
}

impl RenderOnce for Setback {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .id("setback")
            .debug_selector(|| "setback".to_owned())
            .role(Role::Alert)
            .aria_label(self.words.clone())
            .flex()
            .gap(px(12.0))
            .p(px(12.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(skin.warning)
            .child(Glyph::new(self.icon).colour(skin.warning))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.words)
                    .when(!self.advice.is_empty(), |words| {
                        words.child(div().text_color(skin.muted).child(self.advice))
                    }),
            )
    }
}
