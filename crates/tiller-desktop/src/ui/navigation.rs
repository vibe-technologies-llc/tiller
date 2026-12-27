use gpui::{Context, Entity, IntoElement, Render, Role, ScrollHandle, Window, div, prelude::*, px};
use tiller_client::{MachineNote, Page};

use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        parts::{
            icon::Glyph,
            scroll::Scrollbar,
            sight::{KeepsInSight as _, ScrollsToTheFocus, a_stop},
        },
        skin::Skin,
    },
};

const NARROW_BELOW: f32 = 1000.0;
const LOW_BELOW: f32 = 640.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Page(Page),
    Overview,
    Setup,
    Editor,
    Camera,
    Parts,
}

pub struct Navigation {
    desk: Entity<Desk>,
    warned: Option<Warned>,
    scroll: ScrollHandle,
}

struct Warned {
    connection: Entity<Connection>,
    words: Watch<Option<String>>,
    has_lights: Watch<bool>,
}

impl Navigation {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |navigation, _, cx| {
            navigation.follow_the_warnings(cx);
            cx.notify();
        })
        .detach();

        let mut navigation = Self {
            desk,
            warned: None,
            scroll: ScrollHandle::new(),
        };

        navigation.follow_the_warnings(cx);
        navigation
    }

    fn follow_the_warnings(&mut self, cx: &mut Context<Self>) {
        let connection = self.desk.read(cx).connection().cloned();

        if self.warned.as_ref().map(|warned| &warned.connection) == connection.as_ref() {
            return;
        }

        if let Some(connection) = &connection {
            connection.read(cx).read_lights();
        }

        self.warned = connection.map(|connection| Warned {
            words: Watch::new(&connection, Feed::Printer, cx, MachineNote::mark),
            has_lights: Watch::new(&connection, Feed::Lights, cx, |session| {
                Page::Lights.is_offered(session)
            }),
            connection,
        });
    }

    fn mark_on(&self, page: Page) -> Option<String> {
        let warned = self.warned.as_ref().filter(|_| page == Page::Machine)?;

        warned.words.get().clone()
    }

    fn pages(&self, shown: Page) -> Vec<Page> {
        let has_lights = self
            .warned
            .as_ref()
            .is_some_and(|warned| *warned.has_lights.get());

        Page::ALL
            .into_iter()
            .filter(|page| *page != Page::Lights || has_lights || *page == shown)
            .collect()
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
        let pages = self.pages(shown);
        let stops = pages
            .iter()
            .map(|page| a_stop(page.slug(), window, cx))
            .collect::<Vec<_>>();

        let links = pages.into_iter().zip(stops).map(|(page, stop)| {
            let is_shown = page == shown && !self.desk.read(cx).overview();
            let desk = self.desk.clone();
            let mark = self.mark_on(page);
            let spoken = mark.as_ref().map_or_else(
                || page.title().to_owned(),
                |mark| format!("{}, {mark}", page.title()),
            );

            let link = div()
                .id(page.slug())
                .debug_selector(|| page.slug().to_owned())
                .role(Role::Link)
                .aria_label(spoken)
                .aria_selected(is_shown)
                .flex()
                .flex_none()
                .items_center()
                .rounded(px(8.0))
                .cursor_pointer()
                .text_color(if is_shown { skin.text } else { skin.muted })
                .when(is_shown, |link| link.bg(skin.raised))
                .when(!is_shown, |link| {
                    link.hover(|link| link.bg(skin.hover).text_color(skin.text))
                })
                .focus_visible(|link| link.border_color(skin.accent))
                .border_2()
                .border_color(skin.clear())
                .on_click(move |_, _, cx| desk.update(cx, |desk, cx| desk.open_page(page, cx)))
                .child(
                    div()
                        .relative()
                        .child(if is_shown {
                            Glyph::new(page.into()).colour(skin.accent)
                        } else {
                            Glyph::new(page.into())
                        })
                        .children(mark.map(|_| warning_mark(skin))),
                );

            let link = link.keeps_in_sight(&stop);

            if is_narrow {
                link.flex_col()
                    .justify_center()
                    .h(px(if is_low { 42.0 } else { 54.0 }))
                    .text_size(px(12.0))
                    .line_height(px(15.0))
                    .child(short_title(page))
            } else {
                link.h(px(40.0))
                    .px(px(6.0))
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
                    list.px(px(12.0)).py(px(16.0))
                }
            })
            .children(links);

        div()
            .relative()
            .size_full()
            .bg(skin.ground)
            .child(ScrollsToTheFocus::new(&self.scroll, list))
            .child(Scrollbar::new("pages-scrollbar", &self.scroll))
    }
}

fn warning_mark(skin: Skin) -> impl IntoElement {
    div()
        .debug_selector(|| "warning mark".to_owned())
        .absolute()
        .top(px(-3.0))
        .right(px(-3.0))
        .size(px(9.0))
        .rounded_full()
        .border_1()
        .border_color(skin.ground)
        .bg(skin.warning)
}

fn short_title(page: Page) -> &'static str {
    match page {
        Page::Viewer => "G-code",
        page => page.title(),
    }
}
