mod about;
mod importing;
mod prices;
mod prints;
mod statistics;

use std::time::Duration;

use leptos::prelude::*;
use tiller_client::{Day, HistoryBlank, Page, Phase, PrintSearch, Session, Span, Topic};

pub use self::about::{Facts, PrintPage};
#[cfg(debug_assertions)]
pub use self::prints::PrintLine;
use self::{prints::Prints, statistics::StatisticsPanel};
use crate::{
    browser::{every_second, seconds_east, since_the_epoch},
    link::{Feed, Link, expect_link},
    parts::{button::Button, empty::Empty, icon::Icon, tabs::Tabs},
};

#[derive(Clone, Copy)]
pub struct HistoryView {
    tab: RwSignal<usize>,
    search: RwSignal<PrintSearch>,
    span: RwSignal<Span>,
    left_at: StoredValue<i32>,
}

impl HistoryView {
    pub fn new() -> Self {
        Self {
            tab: RwSignal::new(0),
            search: RwSignal::default(),
            span: RwSignal::new(Span::Month),
            left_at: StoredValue::new(0),
        }
    }
}

fn follow_the_news(link: Link) -> Memo<(u64, Phase)> {
    let revision = link.follow(Feed::Topic(Topic::Prints), |session| {
        session.prints().revision()
    });
    let phase = link.follow(Feed::Printer, Session::phase);

    Memo::new(move |_| (revision.get(), phase.get()))
}

fn now_and_east() -> (Duration, fn(Duration) -> i32) {
    (since_the_epoch(), seconds_east)
}

fn follow_the_day() -> Memo<Day> {
    let seconds = every_second();

    Memo::new(move |_| {
        seconds.track();
        Day::of(since_the_epoch(), seconds_east)
    })
}

#[component]
pub fn History() -> impl IntoView {
    let view = expect_context::<HistoryView>();
    let today = follow_the_day();
    let names = ["Prints", "Statistics"].map(str::to_owned).to_vec();

    let link = expect_link();

    let panel = move |index| {
        link.read_prices();

        if index == 0 {
            view! { <Prints today /> }.into_any()
        } else {
            view! { <StatisticsPanel today /> }.into_any()
        }
    };

    view! {
        <h1>{Page::History.title()}</h1>
        <div class="history">
            <Tabs label="History" names selected=view.tab panel />
        </div>
    }
}

#[component]
fn NothingToShow(blank: HistoryBlank) -> impl IntoView {
    let link = expect_link();

    view! {
        <Empty icon=Icon::History title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| {
                    view! {
                        <Button label="Try again" on_press=move |()| link.read_prints_again() />
                    }
                })}
        </Empty>
    }
}

#[cfg(test)]
mod tests;
