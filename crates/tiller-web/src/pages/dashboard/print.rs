use leptos::prelude::*;
use tiller_client::{Action, Afterwards, Blank, DashboardCard, FileDeed, JobCard, Tone};

use super::OldTag;
use crate::{
    browser::{screen_pixels, seconds_east},
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    pages::ViewerDesk,
    parts::{
        button::{IconButton, Look},
        card::Card,
        empty::Empty,
        icon::{Glyph, Icon},
        progress::ProgressFigure,
        toned,
    },
    routes::Router,
    wash::PrintPicture,
};

const PICTURE_SIDE: u32 = 196;

#[component]
pub fn LeadingPrint() -> impl IntoView {
    let link = expect_link();
    let card = follow_the_print(link);
    let is_old = link.is_old();
    let has_a_print = Memo::new(move |_| card.read().is_some());

    let inside = move || {
        if has_a_print.get() {
            view! { <Print card /> }.into_any()
        } else {
            view! { <NothingLeads is_old /> }.into_any()
        }
    };

    view! {
        <section class="hero" aria-label=DashboardCard::Print.title()>
            {inside}
        </section>
    }
}

#[component]
pub fn PrintCard() -> impl IntoView {
    let link = expect_link();
    let card = follow_the_print(link);
    let is_old = link.is_old();
    let has_a_print = Memo::new(move |_| card.read().is_some());

    let inside = move || {
        if has_a_print.get() {
            view! { <Print card /> }.into_any()
        } else {
            view! { <NoPrint /> }.into_any()
        }
    };
    let tools = move || {
        view! {
            <Show when=move || !has_a_print.get()>
                <OldTag is_old />
            </Show>
        }
    };

    view! {
        <Card title=DashboardCard::Print.title() tools>
            {inside}
        </Card>
    }
}

pub fn follow_the_print(link: Link) -> Memo<Option<JobCard>> {
    link.follow(Feed::Printer, |session| JobCard::of(session, seconds_east))
}

#[component]
fn NoPrint() -> impl IntoView {
    let blank = expect_link().follow(Feed::Printer, Blank::without_a_print);

    view! {
        <Empty
            icon=Icon::Printer
            title=move || blank.get().title.to_owned()
            words=move || blank.get().words.to_owned()
        />
    }
}

#[component]
fn NothingLeads(is_old: Memo<bool>) -> impl IntoView {
    let blank = expect_link().follow(Feed::Printer, Blank::without_a_print);

    view! {
        <div class="print-idle">
            <span class="print-idle-icon">
                <Glyph icon=Icon::Printer />
            </span>
            <div class="print-idle-words">
                <h2>{move || blank.get().title}</h2>
                <p>{move || blank.get().words}</p>
                <OldTag is_old />
            </div>
        </div>
    }
}

#[component]
fn Print(card: Memo<Option<JobCard>>) -> impl IntoView {
    let link = expect_link();
    let picture = link.follow(Feed::Printer, |session| {
        session.known().printer.picture(screen_pixels(PICTURE_SIDE))
    });

    let read = move |look: fn(&JobCard) -> String| {
        Memo::new(move |_| card.with(|card| card.as_ref().map_or_default(look)))
    };
    let is = move |look: fn(&JobCard) -> bool| {
        Memo::new(move |_| card.with(|card| card.as_ref().is_some_and(look)))
    };

    let name = read(|card| card.name.clone());
    let headline = read(|card| card.headline.to_owned());
    let message = read(|card| card.message.clone());
    let share = read(|card| card.share.clone());
    let left = Memo::new(move |_| card.with(|card| card.as_ref()?.left.clone()));
    let progress =
        Signal::derive(move || card.with(|card| card.as_ref().map_or(0.0, |card| card.progress)));
    let tone = Signal::derive(move || {
        card.with(|card| card.as_ref().map_or(Tone::Quiet, |card| card.tone))
    });

    let is_old = is(|card| card.is_old);
    let is_running = is(|card| card.can_end);

    view! {
        <div class="print-room">
            <div class="print" data-old=is_old data-ended=move || !is_running.get()>
                <div class="print-picture">
                    <PrintPicture path=picture />
                </div>
                <div class="print-head">
                    <div class="print-about">
                        <div class="print-state">
                            <p class="state" data-tone=move || toned(tone.get())>
                                {headline}
                            </p>
                            <OldTag is_old />
                        </div>
                        <p class="print-name" title=name>
                            {name}
                        </p>
                        <p class="print-message" title=message>
                            {message}
                        </p>
                    </div>
                    <Show when=move || is_running.get()>
                        <div class="print-far">
                            <ProgressFigure label="Print" fraction=progress shown=share />
                            <p class="print-left">
                                {move || {
                                    left
                                        .get()
                                        .map(|left| view! { <span class="number">{left}</span> " left" })
                                }}
                            </p>
                        </div>
                    </Show>
                </div>
                <Facts card />
                <div class="print-buttons">
                    <NextDeed card />
                    <Show when=move || is_running.get()>
                        <ActionButton action=Action::Cancel look=Look::Danger />
                    </Show>
                    <Viewing card />
                </div>
                <WhatFollows card />
            </div>
        </div>
    }
}

#[component]
fn Viewing(card: Memo<Option<JobCard>>) -> impl IntoView {
    let desk = expect_context::<ViewerDesk>();
    let router = expect_context::<Router>();
    let path = Memo::new(move |_| card.with(|card| card.as_ref()?.viewing.clone()));

    let press = move |()| {
        if let Some(path) = path.get_untracked() {
            desk.view(&path, router);
        }
    };

    view! {
        <Show when=move || path.read().is_some()>
            <div class="print-view">
                <IconButton
                    label=FileDeed::View.label()
                    icon=FileDeed::View.icon()
                    on_press=press
                />
            </div>
        </Show>
    }
}

#[component]
fn Facts(card: Memo<Option<JobCard>>) -> impl IntoView {
    let labels = Memo::new(move |_| {
        card.with(|card| {
            card.iter()
                .flat_map(|card| &card.facts)
                .map(|fact| fact.label)
                .collect::<Vec<_>>()
        })
    });
    let value_of = move |label: &'static str| {
        Memo::new(move |_| {
            card.with(|card| {
                card.iter()
                    .flat_map(|card| &card.facts)
                    .find(|fact| fact.label == label)
                    .map(|fact| fact.value.clone())
            })
        })
    };

    view! {
        <dl class="facts">
            <For
                each=move || labels.get()
                key=|label| *label
                children=move |label| {
                    view! {
                        <div>
                            <dt>{label}</dt>
                            <dd class="number">{value_of(label)}</dd>
                        </div>
                    }
                }
            />
        </dl>
    }
}

#[component]
fn WhatFollows(card: Memo<Option<JobCard>>) -> impl IntoView {
    let afterwards = Memo::new(move |_| card.with(|card| card.as_ref()?.afterwards.clone()));

    move || {
        afterwards.get().map(|Afterwards { words, deed }| {
            view! {
                <div class="print-afterwards">
                    <p role="status">{words}</p>
                    <ActionButton
                        action=deed.action
                        label=Signal::stored(deed.label)
                    />
                </div>
            }
        })
    }
}

#[component]
fn NextDeed(card: Memo<Option<JobCard>>) -> impl IntoView {
    let deed = Memo::new(move |last: Option<&Option<_>>| {
        card.with(|card| card.as_ref().map(|card| card.deed.clone()))
            .or_else(|| last.cloned().flatten())
    });
    let action = move || deed.get().map_or(Action::Resume, |deed| deed.action);
    let label = move || deed.get().map_or_default(|deed| deed.label);

    view! {
        <ActionButton
            action=Signal::derive(action)
            label=Signal::derive(label)
            look=Look::Primary
        />
    }
}
