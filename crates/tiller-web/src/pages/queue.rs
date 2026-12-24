mod drag;
mod head;
mod line;
mod list;

use std::{ops::Range, time::Duration};

use leptos::prelude::*;
use tiller_client::{Page, Phase, QueueBlank, QueueRow, Session, Topic};

#[cfg(debug_assertions)]
pub use self::line::QueueLine;
use self::{head::Head, list::QueueList};
use crate::{
    browser::{every_second, seconds_east, since_the_epoch},
    link::{Feed, Link, expect_link},
    parts::{
        button::{Button, Look},
        empty::Empty,
        icon::Icon,
    },
    routes::{Route, Router},
};

type ShownRows = Vec<(usize, QueueRow)>;

fn follow_the_news(link: Link) -> Memo<(u64, Phase, bool)> {
    let revision = link.follow(Feed::Topic(Topic::Queue), |session| {
        session.queue().revision()
    });
    let phase = link.follow(Feed::Printer, Session::phase);
    let has_a_job = link.follow(Feed::Printer, |session| session.printer().has_a_job());

    Memo::new(move |_| (revision.get(), phase.get(), has_a_job.get()))
}

fn follow_the_minute() -> Memo<Duration> {
    let seconds = every_second();

    Memo::new(move |_| {
        seconds.track();
        Duration::from_mins(since_the_epoch().as_secs() / 60)
    })
}

fn follow_the_rows(
    link: Link,
    minute: Signal<Duration>,
    window: Signal<Range<usize>>,
    pixels: u32,
) -> Memo<ShownRows> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        news.get();
        minute.get();

        let window = window.get();
        let first = window.start;

        link.read(|session| {
            QueueRow::of_those(session, window, pixels, since_the_epoch(), seconds_east)
        })
        .into_iter()
        .enumerate()
        .map(|(at, row)| (first + at, row))
        .collect()
    })
}

#[component]
pub fn Queue() -> impl IntoView {
    let link = expect_link();
    let news = follow_the_news(link);

    let minute = follow_the_minute();
    let blank = Memo::new(move |_| {
        news.get();
        link.read(QueueBlank::of)
    });

    link.read_queue();

    let inside = move || match blank.get() {
        Some(blank) => view! { <NothingToShow blank /> }.into_any(),
        None => view! {
            <Head minute />
            <QueueList minute />
        }
        .into_any(),
    };

    view! {
        <div class="queue">
            <div class="queue-head">
                <h1>{Page::Queue.title()}</h1>
                <Show when=move || blank.read().is_none()>
                    <AddFiles look=Look::Plain />
                </Show>
            </div>
            {inside}
        </div>
    }
}

#[component]
fn AddFiles(look: Look) -> impl IntoView {
    let router = expect_context::<Router>();

    view! {
        <Button
            label="Add files"
            look
            icon=Icon::Plus
            on_press=move |()| router.go(&Route::path_to(Page::Files))
        />
    }
}

#[component]
fn NothingToShow(blank: QueueBlank) -> impl IntoView {
    let link = expect_link();

    view! {
        <Empty icon=Icon::Queue title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| {
                    view! { <Button label="Try again" on_press=move |()| link.read_queue_again() /> }
                })}
            {blank.can_add.then(|| view! { <AddFiles look=Look::Primary /> })}
        </Empty>
    }
}

#[cfg(test)]
mod tests;
