use leptos::{
    ev::{self, KeyboardEvent, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{Chart, ChartLine, ChartMoment, Mark, Plot, Stroke, Topic};
use wasm_bindgen::JsCast as _;
use web_sys::Element;

use super::temperatures::colour_of;
use crate::link::{Feed, Link, expect_link};

const HEIGHT: f64 = 180.0;
const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 480.0;
const MIDDLE: f64 = 0.5;

pub fn follow_the_curve(link: Link, width: Signal<f64>) -> Memo<Chart> {
    let newest = link.follow(Feed::Topic(Topic::Temperatures), |session| {
        session.temperatures().newest_at()
    });
    let is_old = link.is_old();

    Memo::new(move |_| {
        let plot = Plot {
            width: width.get(),
            height: HEIGHT,
            span: Chart::SPAN,
        };

        draw_again_with(newest);
        draw_again_with(is_old);
        link.read(|session| Chart::of(session, plot))
    })
}

fn draw_again_with<T: Send + Sync + 'static>(source: Memo<T>) {
    source.with(|_| ());
}

#[component]
pub fn TemperatureChart() -> impl IntoView {
    let link = expect_link();
    let area = NodeRef::<html::Div>::new();
    let width = RwSignal::new(WIDTH_BEFORE_IT_IS_MEASURED);
    let pointed = RwSignal::new(None::<f64>);

    let chart = follow_the_curve(link, width.into());
    let moment = Memo::new(move |_| {
        let share = pointed.get()?;

        draw_again_with(chart);
        link.read(|session| ChartMoment::of(session, Chart::SPAN, share))
    });

    let words = Memo::new(move |_| {
        pointed.track();
        moment.read_untracked().as_ref().map(ChartMoment::in_words)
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
        draw_again_with(chart);
        measure();
    });

    let on_resize = window_event_listener(ev::resize, move |_| measure());

    on_cleanup(move || on_resize.remove());

    let point = move |event: PointerEvent| pointed.set(share_under(&event));
    let on_key = move |event: KeyboardEvent| {
        let share = moved_by(&event.key(), pointed.get_untracked());
        let is_leaving = event.key() == "Escape" && pointed.get_untracked().is_some();

        if share.is_some() || is_leaving {
            event.prevent_default();
            pointed.set(share);
        }
    };

    let colours = Memo::new(move |_| {
        chart.with(|chart| {
            chart
                .lines
                .iter()
                .map(|line| line.colour)
                .collect::<Vec<_>>()
        })
    });
    let grid = Memo::new(move |_| chart.with(|chart| grid(chart, width.get())));
    let levels = Memo::new(move |_| chart.with(|chart| chart.levels.clone()));
    let moments = Memo::new(move |_| chart.with(|chart| chart.moments.clone()));

    view! {
        <figure class="chart">
            <div class="chart-levels" aria-hidden="true">
                {move || labels(&levels.read(), "top", HEIGHT)}
            </div>
            <div
                class="chart-area"
                node_ref=area
                tabindex="0"
                role="group"
                aria-label="Temperatures of the last 20 minutes. The arrow keys read the curve."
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
                    aria-label=move || chart.read().in_words()
                >
                    <path class="chart-grid" d=grid />
                    <For each=move || colours.get() key=|colour| *colour let(colour)>
                        <Line chart colour />
                    </For>
                </svg>
                <Readout moment words />
            </div>
            <div class="chart-names" aria-hidden="true">
                <For each=move || colours.get() key=|colour| *colour let(colour)>
                    <LineName chart colour />
                </For>
            </div>
            <div class="chart-moments" aria-hidden="true">
                {move || labels(&moments.read(), "left", width.get())}
            </div>
        </figure>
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

fn grid(chart: &Chart, width: f64) -> String {
    let levels = chart
        .levels
        .iter()
        .map(|level| format!("M0 {0:.1}H{width:.1}", level.at));
    let moments = chart
        .moments
        .iter()
        .map(|moment| format!("M{:.1} 0V{HEIGHT}", moment.at));

    levels.chain(moments).collect()
}

fn path(strokes: &[Stroke]) -> String {
    strokes
        .iter()
        .flat_map(|stroke| {
            stroke.iter().enumerate().map(|(index, [x, y])| {
                let pen = if index == 0 { 'M' } else { 'L' };

                format!("{pen}{x:.1} {y:.1}")
            })
        })
        .collect()
}

fn of_line<T: Default>(chart: Memo<Chart>, colour: usize, look: impl Fn(&ChartLine) -> T) -> T {
    chart.with(|chart| {
        chart
            .lines
            .iter()
            .find(|line| line.colour == colour)
            .map_or_default(look)
    })
}

#[component]
fn Line(chart: Memo<Chart>, colour: usize) -> impl IntoView {
    view! {
        <g style=colour_of(colour)>
            <path
                class="chart-target"
                d=move || of_line(chart, colour, |line| path(&line.targets))
            />
            <path
                class="chart-line"
                d=move || of_line(chart, colour, |line| path(&line.readings))
            />
        </g>
    }
}

#[component]
fn LineName(chart: Memo<Chart>, colour: usize) -> impl IntoView {
    let place = move || {
        let name_at = of_line(chart, colour, |line| line.name_at);

        format!("{};top:{name_at:.1}px", colour_of(colour))
    };

    view! {
        <span class="chart-name" style=place>
            <span class="swatch"></span>
            <span>{move || of_line(chart, colour, |line| line.name.clone())}</span>
        </span>
    }
}

#[component]
fn Readout(moment: Memo<Option<ChartMoment>>, words: Memo<Option<String>>) -> impl IntoView {
    let readout = move || {
        let ChartMoment {
            share,
            when,
            values,
        } = moment.get()?;
        let is_late = share > MIDDLE;
        let values = values
            .into_iter()
            .map(|value| {
                view! {
                    <li>
                        <span class="swatch" style=colour_of(value.colour)></span>
                        <span class="readout-name">{value.name}</span>
                        <span class="number">{value.temperature}</span>
                    </li>
                }
            })
            .collect_view();

        Some(view! {
            <div class="chart-hair" style=format!("left:{:.2}%", share * 100.0)></div>
            <div class="readout" data-left=is_late>
                <p>{when}</p>
                <ul>{values}</ul>
            </div>
        })
    };

    view! {
        <div aria-hidden="true">{readout}</div>
        <p class="unseen" aria-live="polite">
            {words}
        </p>
    }
}

fn share_under(event: &PointerEvent) -> Option<f64> {
    let area = event
        .current_target()
        .and_then(|target| target.dyn_into::<Element>().ok())?
        .get_bounding_client_rect();
    let share = (f64::from(event.client_x()) - area.left()) / area.width();

    share.is_finite().then(|| share.clamp(0.0, 1.0))
}

fn moved_by(key: &str, from: Option<f64>) -> Option<f64> {
    match key {
        "ArrowLeft" => Some(ChartMoment::stepped(from, -1.0)),
        "ArrowRight" => Some(ChartMoment::stepped(from, 1.0)),
        "Home" => Some(0.0),
        "End" => Some(1.0),
        _ => None,
    }
}
