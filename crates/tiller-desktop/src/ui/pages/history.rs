mod about;
mod line;
mod prices;
mod print_list;
mod prints;
mod statistics;

use std::time::Duration;

use gpui::{
    AnyView, Context, Entity, IntoElement, Pixels, Point, Render, ScrollHandle, Subscription, Task,
    Window, div, prelude::*, px,
};
use tiller_client::{Day, HistoryBlank, Topic};

pub use self::line::print_line;
#[cfg(test)]
pub use self::print_list::PrintList;
use self::{about::About, print_list::Opened, prints::Prints, statistics::StatisticsPanel};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Connection, Heard},
    ui::{
        controls::Controls,
        parts::{button::Button, empty::Empty, icon::Icon, tabs::Tabs},
    },
};

const TABS: [&str; 2] = ["Prints", "Statistics"];
const GAP: f32 = 16.0;
const BETWEEN_LOOKS_AT_THE_CALENDAR: Duration = Duration::from_secs(60);

pub struct History {
    controls: Controls,
    scroll: ScrollHandle,
    tab: usize,
    prints: Entity<Prints>,
    statistics: Option<Entity<StatisticsPanel>>,
    about: Option<Entity<About>>,
    left_at: Point<Pixels>,
    _opening: Subscription,
    _watching_the_calendar: Task<()>,
}

impl History {
    pub fn new(
        controls: Controls,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prints = cx.new(|cx| Prints::new(&controls, scroll.clone(), window, cx));
        let list = prints.read(cx).list.clone();

        controls.connection.read(cx).read_prices();

        Self {
            _opening: cx.subscribe_in(&list, window, |history, _, Opened(id), window, cx| {
                history.open(id, window, cx);
            }),
            _watching_the_calendar: Self::watch_the_calendar(cx),
            controls,
            scroll,
            tab: 0,
            prints,
            statistics: None,
            about: None,
            left_at: Point::default(),
        }
    }

    fn watch_the_calendar(cx: &mut Context<Self>) -> Task<()> {
        let mut day = today();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(BETWEEN_LOOKS_AT_THE_CALENDAR)
                    .await;

                if day == today() {
                    continue;
                }

                day = today();

                let told = this.update(cx, |history, cx| {
                    history.prints.update(cx, Prints::look_again);

                    if let Some(statistics) = &history.statistics {
                        statistics.update(cx, StatisticsPanel::look_again);
                    }

                    if let Some(about) = &history.about {
                        about.update(cx, About::look_again);
                    }
                });

                if told.is_err() {
                    return;
                }
            }
        })
    }

    fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let history = cx.weak_entity();
        let go_back = move |window: &mut Window, cx: &mut gpui::App| {
            let _the_page_may_be_gone =
                history.update(cx, |history, cx| history.go_back(window, cx));
        };
        let about =
            cx.new(|cx| About::new(self.controls.clone(), id.to_owned(), go_back, window, cx));

        self.left_at = self.scroll.offset();
        self.scroll.set_offset(Point::default());
        self.about = Some(about);
        cx.notify();
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.prints.read(cx).list.clone();

        self.about = None;
        self.scroll.set_offset(self.left_at);
        list.update(cx, |list, cx| list.take_the_focus(window, cx));
        cx.notify();
    }

    fn select(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.tab = tab;
        self.controls.connection.read(cx).read_prices();

        if tab > 0 && self.statistics.is_none() {
            let controls = self.controls.clone();

            self.statistics = Some(cx.new(|cx| StatisticsPanel::new(controls, cx)));
        }

        cx.notify();
    }

    #[cfg(test)]
    pub fn prints(&self) -> &Entity<Prints> {
        &self.prints
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(about) = &self.about {
            return div().child(about.clone());
        }

        let history = cx.entity();
        let tabs = Tabs::new("tabs", "History", TABS, self.tab, move |tab, _, cx| {
            history.update(cx, |history, cx| history.select(tab, cx));
        });
        let panel: AnyView = match &self.statistics {
            Some(statistics) if self.tab > 0 => statistics.clone().into(),
            _ => self.prints.clone().into(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(tabs)
            .child(panel)
    }
}

fn today() -> Day {
    Day::of(since_the_epoch(), seconds_east)
}

fn on_news<V: 'static>(
    connection: &Entity<Connection>,
    cx: &mut Context<V>,
    look_again: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Subscription {
    cx.subscribe(connection, move |view, _, Heard(changes), cx| {
        if changes.is_about(Topic::Prints) || changes.is_about(Topic::Phase) {
            look_again(view, cx);
        }
    })
}

fn nothing_to_show(blank: &HistoryBlank, connection: &Entity<Connection>) -> Empty {
    let connection = connection.clone();
    let again = Button::new("again", "Try again")
        .on_press(move |_, cx| connection.read(cx).read_prints_again());

    Empty::new(Icon::History, blank.title, blank.words.clone())
        .when(blank.can_try_again, |empty| empty.child(again))
}
