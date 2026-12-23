mod console;
mod dashboard;
mod history;

use gpui::{
    AnyView, Context, Div, Entity, FontWeight, IntoElement, Render, Role, ScrollHandle, Window,
    div, prelude::*, px,
};
use tiller_client::Page;

use self::console::ConsoleDesk;
#[cfg(test)]
pub use self::dashboard::Draws;
#[cfg(test)]
pub use self::history::PrintList;
pub use self::{
    console::Console,
    dashboard::Dashboard,
    history::{History, print_line},
};
use crate::{
    desk::Desk,
    ui::{
        banner::Banner,
        controls::Controls,
        navigation::Shown,
        parts::{empty::Empty, scroll::Scrollbar},
    },
};

const WIDEST: f32 = 1360.0;

enum Built {
    Dashboard(Entity<Dashboard>),
    History(Entity<History>),
    Console(Entity<Console>),
}

pub struct PageArea {
    banner: Option<Entity<Banner>>,
    parts: Option<AnyView>,
    controls: Option<Controls>,
    page: Option<Built>,
    console_desk: ConsoleDesk,
    scroll: ScrollHandle,
    shown: Shown,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl Built {
    fn view(&self) -> AnyView {
        match self {
            Self::Dashboard(dashboard) => dashboard.clone().into(),
            Self::History(history) => history.clone().into(),
            Self::Console(console) => console.clone().into(),
        }
    }
}

impl PageArea {
    pub fn new(
        desk: &Entity<Desk>,
        banner: Option<Entity<Banner>>,
        parts: Option<AnyView>,
        controls: Option<Controls>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(desk, window, |area, desk, window, cx| {
            let shown = Shown::Page(desk.read(cx).page());

            if area.shown != shown {
                area.shown = shown;
                area.parts = None;
                area.scroll = ScrollHandle::new();
                area.build(window, cx);
                cx.notify();
            }
        })
        .detach();

        let mut area = Self {
            shown: if parts.is_some() {
                Shown::Parts
            } else {
                Shown::Page(desk.read(cx).page())
            },
            banner,
            parts,
            controls,
            page: None,
            console_desk: ConsoleDesk::default(),
            scroll: ScrollHandle::new(),
            #[cfg(test)]
            times_drawn: 0,
        };

        area.build(window, cx);
        area
    }

    fn build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = match (self.shown, &self.controls) {
            (Shown::Page(Page::Dashboard), Some(controls)) => {
                Some(Built::Dashboard(cx.new(|cx| Dashboard::new(controls, cx))))
            }

            (Shown::Page(Page::History), Some(controls)) => {
                Some(Built::History(cx.new(|cx| {
                    History::new(controls.clone(), self.scroll.clone(), window, cx)
                })))
            }

            (Shown::Page(Page::Console), Some(controls)) => {
                let desk = self.console_desk.clone();

                Some(Built::Console(
                    cx.new(|cx| Console::new(controls, desk, window, cx)),
                ))
            }

            _ => None,
        };
    }

    #[cfg(test)]
    pub fn console(&self) -> Option<&Entity<Console>> {
        match &self.page {
            Some(Built::Console(console)) => Some(console),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn dashboard(&self) -> Option<&Entity<Dashboard>> {
        match &self.page {
            Some(Built::Dashboard(dashboard)) => Some(dashboard),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn history(&self) -> Option<&Entity<History>> {
        match &self.page {
            Some(Built::History(history)) => Some(history),
            _ => None,
        }
    }
}

impl Render for PageArea {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let words = match self.shown {
            Shown::Page(page) => page.title(),
            Shown::Parts => "Parts",
        };
        let empty = match (self.shown, &self.page) {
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
            .map(|inside| {
                if matches!(self.page, Some(Built::Console(_))) {
                    inside.min_h_full()
                } else {
                    inside.child(title(words).pb(px(20.0)))
                }
            })
            .children(self.page.as_ref().map(Built::view))
            .children(empty)
            .children(self.parts.clone());

        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("page")
                    .role(Role::Main)
                    .aria_label(words)
                    .track_scroll(&self.scroll)
                    .size_full()
                    .overflow_y_scroll()
                    .child(inside),
            )
            .child(Scrollbar::new("page-scrollbar", &self.scroll))
    }
}

fn title(words: &'static str) -> Div {
    div()
        .text_size(px(22.0))
        .line_height(px(29.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words)
}
