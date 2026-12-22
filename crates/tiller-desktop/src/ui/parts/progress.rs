use gpui::{
    App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px, relative,
};
use tiller_client::Tone;

use crate::ui::skin::Skin;

#[derive(IntoElement)]
pub struct Progress {
    label: SharedString,
    fraction: f64,
    tone: Tone,
}

impl Progress {
    pub fn new(label: impl Into<SharedString>, fraction: f64, tone: Tone) -> Self {
        Self {
            label: label.into(),
            fraction: fraction.clamp(0.0, 1.0),
            tone,
        }
    }
}

impl RenderOnce for Progress {
    #[allow(clippy::cast_possible_truncation)]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .id(self.label.clone())
            .role(Role::ProgressIndicator)
            .aria_label(self.label)
            .aria_numeric_value(self.fraction * 100.0)
            .w_full()
            .h(px(4.0))
            .rounded(px(2.0))
            .bg(skin.border)
            .child(
                div()
                    .h_full()
                    .w(relative(self.fraction as f32))
                    .rounded(px(2.0))
                    .bg(skin.tone(self.tone)),
            )
    }
}
