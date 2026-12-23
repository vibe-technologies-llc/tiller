use std::fmt::Write as _;

use leptos::{
    ev::{self, KeyboardEvent, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{Bar, BarSeries, Bars, Column, Mark};
use wasm_bindgen::JsCast as _;
use web_sys::Element;

const HEIGHT: f64 = 180.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 480.0;
const ROUNDING: f64 = 4.0;
const MIDDLE: f64 = 0.5;

#[component]
pub fn BarChart(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] series: Signal<BarSeries>,
    line: usize,
) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let width = RwSignal::new(WIDTH_BEFORE_IT_IS_MEASURED);
    let pointed = RwSignal::new(None::<usize>);

    let drawn = Memo::new(move |_| series.with(|series| series.draw(width.get(), HEIGHT)));
    let under = Memo::new(move |_| {
        let index = pointed.get()?;
        let bar = *drawn.read().bars.get(index)?;
        let column = series.with(|series| series.columns.get(index).cloned())?;

        Some((bar, column))
    });

    let measure = move || {
        let measured = area
            .get()
            .map(|area| f64::from(area.client_width()))
            .filter(|measured| *measured >= 1.0);

        if let Some(measured) = measured
            && (measured - width.get_untracked()).abs() > 0.5
        {
            width.set(measured);
        }
    };

    Effect::new(move |_| {
        series.with(|_| ());
        measure();
    });

    let on_resize = window_event_listener(ev::resize, move |_| measure());

    on_cleanup(move || on_resize.remove());

    let point = move |event: PointerEvent| {
        let share = share_under(&event);

        pointed.set(series.with_untracked(|series| series.index_at(share?)));
    };
    let on_key = move |event: KeyboardEvent| {
        let from = pointed.get_untracked();
        let moved = series.with_untracked(|series| moved_by(&event.key(), from, series));
        let is_leaving = event.key() == "Escape" && from.is_some();

        if moved.is_some() || is_leaving {
            event.prevent_default();
            pointed.set(moved);
        }
    };

    let spoken = move || {
        format!(
            "{}. One bar for each {}. The arrow keys read them.",
            label.read(),
            series.read().grain
        )
    };

    view! {
        <figure class="chart bar-chart" style=format!("--line:var(--line-{line})")>
            <div class="chart-levels" aria-hidden="true">
                {move || labels(&drawn.read().levels, "top", HEIGHT)}
            </div>
            <div
                class="chart-area"
                node_ref=area
                tabindex="0"
                role="group"
                aria-label=spoken
                on:pointermove=point
                on:pointerdown=point
                on:pointerleave=move |_| pointed.set(None)
                on:pointercancel=move |_| pointed.set(None)
                on:focusout=move |_| pointed.set(None)
                on:keydown=on_key
            >
                <svg
                    viewBox=move || format!("0 0 {} {HEIGHT}", width.get())
                    preserveAspectRatio="none"
                    role="img"
                    aria-label=move || series.read().in_words()
                >
                    <path
                        class="chart-grid"
                        d=move || drawn.with(|drawn| grid(drawn, width.get()))
                    />
                    <path class="chart-bars" d=move || drawn.with(|drawn| outline(&drawn.bars)) />
                    <path
                        class="chart-bars chart-bar-under"
                        d=move || under.get().map(|(bar, _)| outline(&[bar]))
                    />
                </svg>
                {move || under.get().map(|(bar, column)| readout(bar, column, width.get()))}
                <p class="unseen" aria-live="polite">
                    {move || under.get().map(|(_, column)| column.in_words())}
                </p>
            </div>
            <div class="chart-moments" aria-hidden="true">
                {move || labels(&drawn.read().names, "left", width.get())}
            </div>
        </figure>
    }
}

fn readout(bar: Bar, column: Column, width: f64) -> impl IntoView {
    let is_late = bar.middle / width > MIDDLE;

    view! {
        <div class="readout" aria-hidden="true" data-left=is_late>
            <p>{column.when}</p>
            <p class="readout-value number">{column.shown}</p>
            <p>{column.note}</p>
        </div>
    }
}

fn labels(marks: &[Mark], side: &str, whole: f64) -> impl IntoView + use<> {
    marks
        .iter()
        .map(|mark| {
            let place = format!("{side}:{:.2}%", mark.at / whole * 100.0);

            view! { <span style=place>{mark.label.clone()}</span> }
        })
        .collect_view()
}

fn grid(drawn: &Bars, width: f64) -> String {
    let lines: Vec<_> = drawn
        .levels
        .iter()
        .map(|level| format!("M0 {:.1}H{width:.1}", level.at))
        .collect();

    lines.concat()
}

fn outline(bars: &[Bar]) -> String {
    let mut path = String::new();

    for bar in bars.iter().filter(|bar| bar.height > 0.0) {
        let round = ROUNDING.min(bar.width / 2.0).min(bar.height);
        let straight = bar.height - round;
        let flat = bar.width - 2.0 * round;

        let _a_string_takes_everything = write!(
            path,
            "M{:.1} {:.1}v-{straight:.1}q0-{round:.1} {round:.1}-{round:.1}h{flat:.1}\
             q{round:.1} 0 {round:.1} {round:.1}v{straight:.1}z",
            bar.left,
            bar.top + bar.height,
        );
    }

    path
}

fn share_under(event: &PointerEvent) -> Option<f64> {
    let area = event
        .current_target()
        .and_then(|target| target.dyn_into::<Element>().ok())?
        .get_bounding_client_rect();

    Some((f64::from(event.client_x()) - area.left()) / area.width())
}

fn moved_by(key: &str, from: Option<usize>, series: &BarSeries) -> Option<usize> {
    match key {
        "ArrowLeft" => series.stepped(from, false),
        "ArrowRight" => series.stepped(from, true),
        "Home" => series.index_at(0.0),
        "End" => series.index_at(1.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_stands_square_on_the_ground_with_a_rounded_top() {
        let bar = |height| Bar {
            left: 10.0,
            width: 20.0,
            top: 180.0 - height,
            height,
            middle: 20.0,
        };

        assert_eq!(
            outline(&[bar(100.0)]),
            "M10.0 180.0v-96.0q0-4.0 4.0-4.0h12.0q4.0 0 4.0 4.0v96.0z"
        );
        assert_eq!(
            outline(&[bar(2.0)]),
            "M10.0 180.0v-0.0q0-2.0 2.0-2.0h16.0q2.0 0 2.0 2.0v0.0z"
        );
        assert_eq!(outline(&[bar(0.0)]), "");
    }
}
