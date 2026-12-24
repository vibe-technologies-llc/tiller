use gpui::{Context, Entity, IntoElement, Render, Role, ScrollHandle, Window, div, prelude::*, px};
use tiller_client::Page;

use crate::{
    desk::Desk,
    ui::{
        parts::{icon::Glyph, scroll::Scrollbar},
        skin::Skin,
    },
};

const NARROW_BELOW: f32 = 1000.0;
const LOW_BELOW: f32 = 640.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Page(Page),
    Setup,
    Parts,
}

pub struct Navigation {
    desk: Entity<Desk>,
    scroll: ScrollHandle,
}

impl Navigation {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();

        Self {
            desk,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn width(window: &Window) -> f32 {
        if is_narrow(window) { 88.0 } else { 208.0 }
    }
}

fn is_narrow(window: &Window) -> bool {
    window.viewport_size().width < px(NARROW_BELOW)
}

impl Render for Navigation {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_narrow = is_narrow(window);
        let is_low = window.viewport_size().height < px(LOW_BELOW);
        let shown = self.desk.read(cx).page();

        let links = Page::ALL.map(|page| {
            let is_shown = page == shown;
            let desk = self.desk.clone();

            let link = div()
                .id(page.slug())
                .debug_selector(|| page.slug().to_owned())
                .tab_index(0)
                .role(Role::Link)
                .aria_label(page.title())
                .aria_selected(is_shown)
                .flex()
                .flex_none()
                .items_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .text_color(if is_shown { skin.accent } else { skin.muted })
                .when(is_shown, |link| link.bg(skin.raised))
                .when(!is_shown, |link| {
                    link.hover(|link| link.bg(skin.hover).text_color(skin.text))
                })
                .focus_visible(|link| link.border_color(skin.accent))
                .border_2()
                .border_color(skin.clear())
                .on_click(move |_, _, cx| desk.update(cx, |desk, cx| desk.open_page(page, cx)))
                .child(Glyph::new(page.into()));

            if is_narrow {
                link.flex_col()
                    .justify_center()
                    .h(px(if is_low { 42.0 } else { 54.0 }))
                    .text_size(px(12.0))
                    .line_height(px(15.0))
                    .child(short_title(page))
            } else {
                link.h(px(40.0))
                    .px(px(10.0))
                    .gap(px(12.0))
                    .child(page.title())
            }
        });

        let list = div()
            .id("pages")
            .role(Role::Navigation)
            .aria_label("Pages")
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(if is_low && is_narrow { 0.0 } else { 2.0 }))
            .map(|list| {
                if is_narrow {
                    list.px(px(4.0)).py(px(if is_low { 2.0 } else { 8.0 }))
                } else {
                    list.px(px(8.0)).py(px(16.0))
                }
            })
            .children(links);

        div()
            .relative()
            .size_full()
            .border_r_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .child(list)
            .child(Scrollbar::new("pages-scrollbar", &self.scroll))
    }
}

fn short_title(page: Page) -> &'static str {
    match page {
        Page::Viewer => "G-code",
        page => page.title(),
    }
}
