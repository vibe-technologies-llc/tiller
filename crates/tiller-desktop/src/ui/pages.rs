use gpui::{
    AnyView, Context, Entity, FontWeight, IntoElement, Render, Role, ScrollHandle, Window, div,
    prelude::*, px,
};
use tiller_client::Page;

use crate::{
    desk::Desk,
    ui::{
        banner::Banner,
        navigation::Shown,
        parts::{empty::Empty, scroll::Scrollbar},
    },
};

const WIDEST: f32 = 1360.0;

pub struct PageArea {
    banner: Option<Entity<Banner>>,
    parts: Option<AnyView>,
    scroll: ScrollHandle,
    shown: Shown,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl PageArea {
    pub fn new(
        desk: &Entity<Desk>,
        banner: Option<Entity<Banner>>,
        parts: Option<AnyView>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(desk, |area, desk, cx| {
            let shown = Shown::Page(desk.read(cx).page());

            if area.shown != shown {
                area.shown = shown;
                area.parts = None;
                area.scroll = ScrollHandle::new();
                cx.notify();
            }
        })
        .detach();

        Self {
            shown: if parts.is_some() {
                Shown::Parts
            } else {
                Shown::Page(desk.read(cx).page())
            },
            banner,
            parts,
            scroll: ScrollHandle::new(),
            #[cfg(test)]
            times_drawn: 0,
        }
    }
}

impl Render for PageArea {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let title = match self.shown {
            Shown::Page(page) => page.title(),
            Shown::Parts => "Parts",
        };
        let empty = match (self.shown, &self.parts) {
            (Shown::Page(page), None) => Some(Empty::new(
                page.into(),
                Page::NOT_BUILT_YET,
                page.will_hold(),
            )),

            _ => None,
        };

        let inside = div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .max_w(px(WIDEST))
            .p(px(24.0))
            .children(self.banner.clone())
            .child(
                div()
                    .pb(px(20.0))
                    .text_size(px(22.0))
                    .line_height(px(29.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .children(empty)
            .children(self.parts.clone());

        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("page")
                    .role(Role::Main)
                    .aria_label(title)
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .child(inside),
            )
            .child(Scrollbar::new("page-scrollbar", &self.scroll))
    }
}
