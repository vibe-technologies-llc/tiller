use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::{
    parts::icon::{Glyph, Icon},
    skin::{Sheet as _, Skin},
};

const WIDEST_LINE: f32 = 400.0;

#[derive(IntoElement)]
pub struct Empty {
    icon: Icon,
    title: SharedString,
    words: SharedString,
    deeds: Vec<AnyElement>,
    is_in_a_card: bool,
}

impl Empty {
    pub fn new(icon: Icon, title: impl Into<SharedString>, words: impl Into<SharedString>) -> Self {
        Self {
            icon,
            title: title.into(),
            words: words.into(),
            deeds: Vec::new(),
            is_in_a_card: false,
        }
    }

    pub fn in_a_card(self) -> Self {
        Self {
            is_in_a_card: true,
            ..self
        }
    }
}

impl ParentElement for Empty {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.deeds.extend(elements);
    }
}

impl RenderOnce for Empty {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .px(px(16.0))
            .map(|empty| {
                if self.is_in_a_card {
                    empty.py(px(16.0))
                } else {
                    empty.py(px(48.0)).sheet(skin)
                }
            })
            .child(Glyph::new(self.icon).size(px(32.0)).colour(skin.muted))
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .child(
                div()
                    .max_w(px(WIDEST_LINE))
                    .text_center()
                    .text_color(skin.muted)
                    .child(self.words),
            )
            .when(!self.deeds.is_empty(), |empty| {
                empty.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.0))
                        .pt(px(8.0))
                        .children(self.deeds),
                )
            })
    }
}
