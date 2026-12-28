use leptos::prelude::*;
use tiller_client::{Action, Place, STOP_KEY, ShownJob, Topic};

use crate::{
    browser::hostname,
    link::{Feed, expect_link},
    parts::{
        icon::{Glyph, Icon},
        progress::ProgressFigure,
        toned,
    },
};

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
    let is_old = link.is_old();

    view! {
        <header class="header" data-old=move || is_old.get()>
            <EmergencyStop />
            <div class="header-printer">
                <a class="all-printers" href="/dashboard/printers" title="All printers"
                    aria-label=move || format!("{}, {}, all printers",printer_name.get(),state.get().1)>
                    <span class="header-name">{printer_name} <Glyph icon=Icon::Down /></span>
                    <span class="state" role="status" data-tone=move || state.get().0>
                        {move || state.get().1}
                    </span>
                </a>
                <WayHere />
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
fn WayHere() -> impl IntoView {
    let link = expect_link();
    let ways = link.follow(Feed::Topic(Topic::Ways), |session| session.ways().clone());

    let is_away = Memo::new(move |_| ways.read().leads_away(&hostname()));
    let page_at_home = move || {
        ways.read().page_at_home().map(|page| {
            view! {
                <a class="link" href=page rel="noreferrer">
                    "Open it at its own address"
                </a>
            }
        })
    };

    view! {
        <Show when=move || is_away.get()>
            <details class="way-here">
                <summary>{Place::Away.label()}</summary>
                <div class="way-here-words">
                    <p>{Place::A_PAGE_FROM_AWAY}</p>
                    {page_at_home}
                </div>
            </details>
        </Show>
    }
}

#[component]
fn EmergencyStop() -> impl IntoView {
    let link = expect_link();
    let printers = expect_context::<crate::overview::Printers>();
    let label = move || {
        if printers.several() {
            tiller_client::OverviewRow::stop(&printers.name.read())
        } else {
            "Stop".to_owned()
        }
    };
    let is_out_of_reach = link.follow(Feed::Printer, |session| {
        !session.offer(&Action::EmergencyStop).is_offered()
    });

    view! {
        <button
            type="button"
            class="stop"
            aria-label=move || if printers.several() { label() } else { Action::EmergencyStop.label() }
            aria-keyshortcuts=STOP_KEY.spelled_out
            aria-disabled=move || is_out_of_reach.get().then_some("true")
            on:click=move |_| {
                link.emergency_stop();
            }
        >
            <Glyph icon=Icon::Stop />
            <span class="stop-words">
                <span class="stop-name">{label}</span> <span class="stop-key">{STOP_KEY.shown}</span>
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
    let fraction =
        Signal::derive(move || job.with(|job| job.as_ref().map_or(0.0, |job| job.progress)));

    view! {
        <div class="header-job">
            <Show when=move || has_a_job.get()>
                <p class="job-name">{read(|job| job.name.clone())}</p>
                <p class="job-left">{left}</p>
                <ProgressFigure
                    label="Print"
                    fraction
                    shown=Signal::derive(read(|job| job.share.clone()))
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
    let is_old = link.is_old();
    let is_on = Memo::new(move |_| heater.get().is_some_and(|(_, _, is_on)| is_on));
    let degrees = move || link.units().read().degrees;

    let temperature = Memo::new(move |_| {
        degrees().temperature(heater.get().map(|(temperature, ..)| temperature))
    });
    let target = Memo::new(move |_| degrees().target(heater.get().map(|(_, target, _)| target)));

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::bench::{Bench, assert_tells_the_share_as_a_figure};

    #[test]
    fn the_header_tells_the_progress_of_a_print_as_a_figure_and_draws_no_bar() {
        let bench = Bench::with(json!({
            "print_stats": {"filename": "benchy.gcode", "state": "printing"},
            "virtual_sdcard": {"progress": 0.25}
        }));

        provide_context(bench.link);

        let html = view! { <JobReadout /> }.to_html();

        assert_tells_the_share_as_a_figure(&html);
    }
}
