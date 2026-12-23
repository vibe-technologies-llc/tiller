use leptos::prelude::*;
use tiller_client::{Action, STOP_KEY, Session, Tone, format};

use crate::{
    link::{Feed, expect_link},
    parts::{
        icon::{Glyph, Icon},
        progress::Progress,
        toned,
    },
};

#[derive(Clone, Debug, PartialEq)]
struct ShownJob {
    name: String,
    progress: f64,
    left: Option<String>,
    tone: Tone,
}

impl ShownJob {
    fn of(session: &Session) -> Option<Self> {
        let printer = session.known().printer;
        let job = printer.job();
        let is_under_way = !session.summary().is_trouble;

        printer.has_a_job().then(|| Self {
            name: job.name().to_owned(),
            progress: job.progress,
            left: is_under_way.then(|| format::time_left(job.time_left.best())),
            tone: if !is_under_way {
                Tone::Quiet
            } else if printer.is_paused() {
                Tone::Warning
            } else {
                Tone::Good
            },
        })
    }
}

#[component]
pub fn Header(printer_name: Signal<String>) -> impl IntoView {
    let link = expect_link();
    let state = link.follow(Feed::Printer, |session| {
        let summary = session.summary();

        (toned(summary.tone), summary.headline)
    });
    let heaters = link.follow(Feed::Printer, |session| {
        session
            .known()
            .printer
            .heaters()
            .iter()
            .map(|heater| (heater.object.clone(), heater.name.clone()))
            .collect::<Vec<_>>()
    });
    let is_old = link.follow(Feed::Printer, |session| session.known().old_since.is_some());

    view! {
        <header class="header" data-old=move || is_old.get()>
            <EmergencyStop />
            <div class="header-printer">
                <p class="header-name">{printer_name}</p>
                <p class="state" role="status" data-tone=move || state.get().0>
                    {move || state.get().1}
                </p>
            </div>
            <JobReadout />
            <ul class="header-heaters" aria-label="Temperatures">
                <For each=move || heaters.get() key=Clone::clone let((object, name))>
                    <HeaterReadout object name />
                </For>
            </ul>
        </header>
    }
}

#[component]
fn EmergencyStop() -> impl IntoView {
    let link = expect_link();
    let is_out_of_reach = link.follow(Feed::Printer, |session| {
        !session.offer(&Action::EmergencyStop).is_offered()
    });

    view! {
        <button
            type="button"
            class="stop"
            aria-label=Action::EmergencyStop.label()
            aria-keyshortcuts=STOP_KEY.spelled_out
            aria-disabled=move || is_out_of_reach.get().then_some("true")
            on:click=move |_| {
                link.emergency_stop();
            }
        >
            <Glyph icon=Icon::Stop />
            <span class="stop-words">
                "Stop" <span class="stop-key">{STOP_KEY.shown}</span>
            </span>
        </button>
    }
}

#[component]
fn JobReadout() -> impl IntoView {
    let link = expect_link();
    let job = link.follow(Feed::Printer, ShownJob::of);
    let has_a_job = Memo::new(move |_| job.read().is_some());

    let read = move |look: fn(&ShownJob) -> String| {
        move || job.with(|job| job.as_ref().map_or_default(look))
    };
    let left = move || {
        let left = job.with(|job| job.as_ref()?.left.clone())?;

        Some(view! {
            <span class="number">{left}</span>
            " left"
        })
    };
    let fraction = move || job.with(|job| job.as_ref().map_or(0.0, |job| job.progress));
    let tone =
        Signal::derive(move || job.with(|job| job.as_ref().map_or(Tone::Good, |job| job.tone)));

    view! {
        <div class="header-job">
            <Show when=move || has_a_job.get()>
                <p class="job-name">{read(|job| job.name.clone())}</p>
                <p class="job-left">{left}</p>
                <p class="job-share number">{read(|job| format::progress(job.progress))}</p>
                <Progress
                    label="Print"
                    fraction
                    shown=read(|job| format::progress(job.progress))
                    tone
                />
            </Show>
        </div>
    }
}

#[component]
fn HeaterReadout(object: String, name: String) -> impl IntoView {
    let link = expect_link();
    let feed = Feed::Object(object.clone());

    let heater = link.follow(feed, move |session| {
        session
            .known()
            .printer
            .heater(&object)
            .map(|heater| (heater.temperature, heater.target, heater.is_on()))
    });
    let is_old = link.follow(Feed::Printer, |session| session.known().old_since.is_some());
    let is_on = Memo::new(move |_| heater.get().is_some_and(|(_, _, is_on)| is_on));
    let temperature =
        Memo::new(move |_| format::temperature(heater.get().map(|(temperature, ..)| temperature)));
    let target = Memo::new(move |_| format::target(heater.get().map(|(_, target, _)| target)));

    view! {
        <li class="heater" data-on=move || is_on.get()>
            <span class="heater-name">{name} {move || is_old.get().then_some(", old")}</span>
            <span class="heater-now number">{temperature}</span>
            <span class="heater-target number">
                <span class="unseen">"target "</span>
                {target}
            </span>
        </li>
    }
}
