use gpui::{App, IntoElement, Pixels, RenderOnce, Rgba, Window, prelude::*, px, svg};
pub use tiller_client::Icon;

use crate::assets::path_of;

const USUAL_SIZE: Pixels = px(20.0);

#[derive(IntoElement)]
pub struct Glyph {
    icon: Icon,
    size: Pixels,
    colour: Option<Rgba>,
}

impl Glyph {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: USUAL_SIZE,
            colour: None,
        }
    }

    pub fn size(self, size: Pixels) -> Self {
        Self { size, ..self }
    }

    pub fn colour(self, colour: Rgba) -> Self {
        Self {
            colour: Some(colour),
            ..self
        }
    }
}

impl RenderOnce for Glyph {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let ink = window.text_style().color;

        svg()
            .flex_none()
            .size(self.size)
            .path(path_of(self.icon))
            .text_color(self.colour.map_or(ink, Into::into))
    }
}
