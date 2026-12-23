use gpui::{App, IntoElement, RenderOnce, Window, div, prelude::*, px, rgb};

use crate::ui::skin::Skin;

#[derive(IntoElement)]
pub struct Glow {
    lit: Option<[u8; 3]>,
}

impl Glow {
    pub fn new(lit: Option<[u8; 3]>) -> Self {
        Self { lit }
    }
}

impl RenderOnce for Glow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let packed = self
            .lit
            .map(|[red, green, blue]| u32::from_be_bytes([0, red, green, blue]));

        div()
            .flex_none()
            .size(px(12.0))
            .rounded_full()
            .border_1()
            .border_color(Skin::of(cx).muted)
            .when_some(packed, |dot, packed| dot.bg(rgb(packed)))
    }
}
