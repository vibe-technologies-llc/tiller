use gpui::{
    App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px, relative,
};
use tiller_client::Ranked;

use crate::ui::{fonts::EvenFigures as _, skin::Skin};

#[derive(IntoElement)]
pub struct Ranking {
    label: SharedString,
    ranked: Vec<Ranked>,
}

impl Ranking {
    pub fn new(label: impl Into<SharedString>, ranked: Vec<Ranked>) -> Self {
        Self {
            label: label.into(),
            ranked,
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn share_of(one: &Ranked) -> f32 {
    one.share.clamp(0.0, 1.0) as f32
}

impl RenderOnce for Ranking {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let rows = self.ranked.into_iter().enumerate().map(|(index, one)| {
            let colour = one.tone.map_or(skin.text, |tone| skin.tone(tone));
            let spoken = format!("{}: {}. {}", one.name, one.value, one.note);

            let bar = div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(skin.border)
                .child(
                    div()
                        .h_full()
                        .rounded(px(2.0))
                        .w(relative(share_of(&one)))
                        .bg(colour),
                );

            div()
                .id(index)
                .role(Role::ListItem)
                .aria_label(spoken)
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .justify_between()
                        .gap(px(12.0))
                        .child(div().flex_1().min_w_0().truncate().child(one.name))
                        .child(div().flex_none().even_figures().child(one.value)),
                )
                .child(bar)
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(18.0))
                        .text_color(skin.muted)
                        .child(one.note),
                )
        });

        div()
            .id(self.label.clone())
            .role(Role::List)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .gap(px(14.0))
            .children(rows)
    }
}
