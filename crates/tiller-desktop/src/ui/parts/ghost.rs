use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, Pixels, Point, Render, SharedString,
    Window, div, prelude::*, px,
};

use crate::ui::skin::Skin;

const BESIDE_THE_POINTER: f32 = 14.0;

pub struct Ghost {
    words: SharedString,
    held_at: Point<Pixels>,
}

impl Ghost {
    pub fn of(
        words: impl Into<SharedString>,
        held_at: Point<Pixels>,
        cx: &mut App,
    ) -> Entity<Self> {
        let words = words.into();

        cx.new(|_| Self { words, held_at })
    }
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .pl(self.held_at.x + px(BESIDE_THE_POINTER))
            .pt(self.held_at.y)
            .child(
                div()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(skin.accent)
                    .bg(skin.raised)
                    .text_color(skin.text)
                    .text_size(px(13.0))
                    .whitespace_nowrap()
                    .child(self.words.clone()),
            )
    }
}
