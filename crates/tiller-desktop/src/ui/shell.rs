use gpui::{Context, FontWeight, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::Page;

use crate::ui::{fonts::SANS, skin::Skin};

pub struct Shell {
    page: Page,
    skin: Skin,
}

impl Shell {
    pub fn new(page: Page) -> Self {
        Self {
            page,
            skin: Skin::from(&tiller_theme::default_theme()),
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = self.skin;

        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .w(px(208.0))
            .px(px(8.0))
            .py(px(16.0))
            .border_r_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .children(Page::ALL.map(|page| {
                let is_shown = page == self.page;

                div()
                    .id(page.slug())
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .text_color(if is_shown { skin.accent } else { skin.muted })
                    .when(is_shown, |link| link.bg(skin.raised))
                    .hover(|link| link.bg(skin.hover))
                    .child(page.title())
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.page = page;
                        cx.notify();
                    }))
            }))
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = self.skin;

        div()
            .size_full()
            .flex()
            .bg(skin.ground)
            .text_color(skin.text)
            .font_family(SANS)
            .text_size(px(14.0))
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .p(px(24.0))
                    .child(
                        div()
                            .text_size(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page.title()),
                    )
                    .child(
                        div()
                            .mt(px(16.0))
                            .text_color(skin.muted)
                            .child(format!("{} is not built yet.", self.page.title())),
                    ),
            )
    }
}
