use std::time::Duration;

use leptos::prelude::*;
use tiller_client::{Action, Deed, Fact, QueueHead, QueueWork, Tone};

use super::follow_the_news;
use crate::{
    browser::{seconds_east, since_the_epoch},
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, toned},
};

pub fn follow_the_head(link: Link, minute: Signal<Duration>) -> Memo<Option<QueueHead>> {
    let news = follow_the_news(link);
    let print = link.follow(Feed::Printer, |session| {
        let printer = session.printer();

        (
            printer.klippy().state,
            printer.is_paused(),
            printer.job().file.clone(),
        )
    });

    Memo::new(move |_| {
        news.get();
        minute.get();
        print.get();
        link.read(|session| QueueHead::of(session, since_the_epoch(), seconds_east))
    })
}

#[component]
pub fn Head(#[prop(into)] minute: Signal<Duration>) -> impl IntoView {
    let head = follow_the_head(expect_link(), minute);

    let read = move |look: fn(&QueueHead) -> String| {
        Memo::new(move |_| head.with(|head| head.as_ref().map_or_default(look)))
    };
    let deed = move |look: fn(&QueueHead) -> &Deed| {
        Memo::new(move |last: Option<&Option<Deed>>| {
            head.with(|head| head.as_ref().map(|head| look(head).clone()))
                .or_else(|| last.cloned().flatten())
        })
    };

    let headline = read(|head| head.headline.clone());
    let why = read(|head| head.why.clone().unwrap_or_default());
    let words = read(|head| head.words.clone());
    let facts = Memo::new(move |_| {
        head.with(|head| {
            head.as_ref()
                .map_or_else(Vec::new, |head| head.facts.clone())
        })
    });
    let tone = Memo::new(move |_| {
        toned(head.with(|head| head.as_ref().map_or(Tone::Quiet, |head| head.tone)))
    });

    view! {
        <section class="card queue-state" aria-label="State of the queue">
            <div class="card-body">
                <div class="queue-says" role="status">
                    <p class="queue-headline state" data-tone=tone>
                        {headline}
                    </p>
                    <p class="queue-why">{why}</p>
                    <p>{words}</p>
                </div>
                <dl class="facts">{move || facts.get().into_iter().map(shown).collect_view()}</dl>
                <div class="print-buttons">
                    <NextDeed deed=deed(|head| &head.deed) />
                    <Emptying deed=deed(|head| &head.clearing) />
                </div>
            </div>
        </section>
    }
}

fn shown(fact: Fact) -> impl IntoView {
    view! {
        <div>
            <dt>{fact.label}</dt>
            <dd class="number">{fact.value}</dd>
        </div>
    }
}

fn action_of(deed: Memo<Option<Deed>>) -> Signal<Action> {
    Signal::derive(move || {
        deed.get()
            .map_or(Action::Queue(QueueWork::Pause), |deed| deed.action)
    })
}

#[component]
fn NextDeed(deed: Memo<Option<Deed>>) -> impl IntoView {
    let action = action_of(deed);
    let look = move || match action.get() {
        Action::Queue(QueueWork::Start) => Look::Primary,
        _ => Look::Plain,
    };

    view! { <ActionButton action look=Signal::derive(look) /> }
}

#[component]
fn Emptying(deed: Memo<Option<Deed>>) -> impl IntoView {
    view! { <ActionButton action=action_of(deed) look=Look::Bare /> }
}
