use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::skin::{Sheet as _, Skin};

#[derive(IntoElement)]
pub struct Card {
    title: SharedString,
    said_once: Option<SharedString>,
    tools: Vec<AnyElement>,
    is_bare: bool,
    body: Vec<AnyElement>,
}

impl Card {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            said_once: None,
            tools: Vec::new(),
            is_bare: false,
            body: Vec::new(),
        }
    }

    #[cfg(all(test, target_os = "linux"))]
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn bare(self) -> Self {
        Self {
            is_bare: true,
            ..self
        }
    }

    pub fn said_once(self, reason: Option<SharedString>) -> Self {
        Self {
            said_once: reason,
            ..self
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
        let said_selector = format!("said once in {}", self.title);

        let said = self.said_once.map(|reason| {
            div()
                .debug_selector(|| said_selector)
                .text_size(px(13.0))
                .text_color(skin.warning)
                .child(reason)
        });

        div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .debug_selector(|| selector)
            .when(!self.is_bare, |card| card.sheet(skin))
            .when(!self.is_bare, |card| {
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .min_h(px(54.0))
                        .pl(px(20.0))
                        .pr(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .py(px(12.0))
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.title),
                        )
                        .when(!self.tools.is_empty(), |header| {
                            header.child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .gap(px(4.0))
                                    .children(self.tools),
                            )
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .map(|body| {
                        if self.is_bare {
                            body.pb(px(12.0))
                        } else {
                            body.px(px(20.0)).pt(px(2.0)).pb(px(20.0))
                        }
                    })
                    .children(said)
                    .children(self.body),
            )
    }
}
