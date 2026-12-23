use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::skin::Skin;

#[derive(IntoElement)]
pub struct Card {
    title: SharedString,
    tools: Vec<AnyElement>,
    body: Vec<AnyElement>,
}

impl Card {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            tools: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn tool(mut self, tool: impl IntoElement) -> Self {
        self.tools.push(tool.into_any_element());
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let selector = format!("card {}", self.title);

        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .debug_selector(|| selector)
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(48.0))
                    .pl(px(16.0))
                    .pr(px(8.0))
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .child(div().flex().gap(px(4.0)).children(self.tools)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .p(px(16.0))
                    .children(self.body),
            )
    }
}
