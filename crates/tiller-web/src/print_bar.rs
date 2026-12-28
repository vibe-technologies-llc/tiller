#[cfg(test)]
mod tests;

use leptos::prelude::*;
use tiller_client::{Action, JobCard, Page, Tone};

use crate::{
    browser::{screen_pixels, seconds_east},
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, icon::Icon, progress::ProgressFigure, toned},
    routes::Route,
    wash::PrintPicture,
};

const PICTURE_SIDE: u32 = 48;

#[derive(Clone, Debug, PartialEq)]
struct BarDeed {
    action: Action,
    label: String,
    icon: Icon,
}

#[component]
pub fn PrintBar(#[prop(into)] route: Signal<Route>) -> impl IntoView {
    let link = expect_link();
    let card = follow_the_print_under_way(link);
    let has_a_print = Memo::new(move |_| card.read().is_some());
    let is_shown =
        Memo::new(move |_| has_a_print.get() && leaves_the_print_to_the_bar(&route.read()));

    view! {
        <Show when=move || is_shown.get()>
            <Bar card />
        </Show>
    }
}

fn leaves_the_print_to_the_bar(route: &Route) -> bool {
    match route {
        Route::Page(Page::Dashboard) | Route::Printers => false,
        #[cfg(debug_assertions)]
        Route::Parts => false,
        _ => true,
    }
}

fn follow_the_print_under_way(link: Link) -> Memo<Option<JobCard>> {
    link.follow(Feed::Printer, |session| {
        JobCard::of(session, seconds_east).filter(|card| card.can_end)
    })
}

fn next_deed(card: &JobCard) -> BarDeed {
    BarDeed {
        icon: match card.deed.action {
            Action::Pause => Icon::Pause,
            _ => Icon::Play,
        },
        action: card.deed.action.clone(),
        label: card.deed.label.clone(),
    }
}

fn cancelling() -> BarDeed {
    BarDeed {
        action: Action::Cancel,
        label: Action::Cancel.label(),
        icon: Icon::Close,
    }
}

#[component]
fn Bar(card: Memo<Option<JobCard>>) -> impl IntoView {
    let is_old =
        Memo::new(move |_| card.with(|card| card.as_ref().is_some_and(|card| card.is_old)));

    view! {
        <div class="print-bar" data-old=is_old>
            <About card />
            <Deeds card />
            <HowFar card />
        </div>
    }
}

#[component]
fn About(card: Memo<Option<JobCard>>) -> impl IntoView {
    let link = expect_link();
    let picture = link.follow(Feed::Printer, |session| {
        session.known().printer.picture(screen_pixels(PICTURE_SIDE))
    });

    let read = move |look: fn(&JobCard) -> String| {
        Memo::new(move |_| card.with(|card| card.as_ref().map_or_default(look)))
    };
    let name = read(|card| card.name.clone());
    let headline = read(|card| card.headline.to_owned());
    let spoken = read(|card| {
        format!(
            "{}, {}, {}. Open the dashboard",
            card.name, card.headline, card.share
        )
    });
    let tone = move || toned(card.with(|card| card.as_ref().map_or(Tone::Quiet, |card| card.tone)));

    view! {
        <a class="print-bar-about" href=Route::path_to(Page::Dashboard) aria-label=spoken>
            <div class="print-bar-picture">
                <PrintPicture path=picture />
            </div>
            <div class="print-bar-words">
                <span class="print-bar-name" title=name>
                    {name}
                </span>
                <span class="state" data-tone=tone>
                    {headline}
                </span>
            </div>
        </a>
    }
}

#[component]
fn Deeds(card: Memo<Option<JobCard>>) -> impl IntoView {
    let next = Memo::new(move |last: Option<&Option<BarDeed>>| {
        card.with(|card| card.as_ref().map(next_deed))
            .or_else(|| last.cloned().flatten())
    });
    let action = move || next.get().map_or(Action::Resume, |deed| deed.action);
    let label = move || next.get().map_or_default(|deed| deed.label);
    let icon = move || next.get().map(|deed| deed.icon);
    let cancel = cancelling();

    view! {
        <div class="print-bar-deeds">
            <ActionButton
                action=Signal::derive(action)
                label=Signal::derive(label)
                icon=Signal::derive(icon)
                look=Look::Primary
            />
            <ActionButton action=cancel.action icon=cancel.icon />
        </div>
    }
}

#[component]
fn HowFar(card: Memo<Option<JobCard>>) -> impl IntoView {
    let share = Memo::new(move |_| {
        card.with(|card| card.as_ref().map_or_default(|card| card.share.clone()))
    });
    let left = Memo::new(move |_| card.with(|card| card.as_ref()?.left.clone()));
    let progress =
        Signal::derive(move || card.with(|card| card.as_ref().map_or(0.0, |card| card.progress)));

    view! {
        <div class="print-bar-far">
            <p class="print-left">
                {move || left.get().map(|left| view! { <span class="number">{left}</span> " left" })}
            </p>
            <ProgressFigure label="Print" fraction=progress shown=share />
        </div>
    }
}
