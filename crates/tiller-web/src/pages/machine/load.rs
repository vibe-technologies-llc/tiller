use leptos::prelude::*;
use tiller_client::{Load, LoadCurve, Plot, Stroke, Topic};

use crate::{
    link::{Feed, expect_link},
    parts::card::Card,
};

const PLOT: Plot = Plot {
    width: 300.0,
    height: 48.0,
    span: Load::SPAN,
};

fn path_along(strokes: &[Stroke]) -> String {
    strokes
        .iter()
        .flat_map(|stroke| {
            let last = stroke.last().copied();
            let points = stroke.iter().copied().enumerate().map(|(at, [x, y])| {
                let command = if at == 0 { 'M' } else { 'L' };

                format!("{command}{x} {y}")
            });

            points.chain(last.map(|[x, y]| format!("L{x} {y}")))
        })
        .collect()
}

#[component]
pub fn LoadCard() -> impl IntoView {
    let load = expect_link().follow(Feed::Topic(Topic::Load), |session| Load::of(session, PLOT));
    let is_known = Memo::new(move |_| load.read().is_some());

    view! {
        <Show when=move || is_known.get()>
            <Card
                title=Load::TITLE
                tools=|| view! { <span class="card-note">{Load::SPAN_IN_WORDS}</span> }
            >
                <Curves load />
            </Card>
        </Show>
    }
}

#[component]
pub fn Curves(#[prop(into)] load: Signal<Option<Load>>) -> impl IntoView {
    let names = Memo::new(move |_| {
        load.read()
            .iter()
            .flat_map(|load| &load.curves)
            .map(|curve| curve.name)
            .collect::<Vec<_>>()
    });
    let is_old = Memo::new(move |_| load.read().as_ref().is_some_and(|load| load.is_old));

    view! {
        <ul class="curves" data-old=is_old>
            <For each=move || names.get() key=|name| *name let(name)>
                <Curve name load />
            </For>
        </ul>
    }
}

#[component]
fn Curve(name: &'static str, load: Signal<Option<Load>>) -> impl IntoView {
    let shown = move |look: fn(&LoadCurve) -> String| {
        Memo::new(move |_| {
            load.read()
                .iter()
                .flat_map(|load| &load.curves)
                .find(|curve| curve.name == name)
                .map(look)
        })
    };

    let now = shown(|curve| curve.now.clone());
    let beside = shown(|curve| curve.beside.clone());
    let words = shown(|curve| curve.words.clone());
    let path = shown(|curve| path_along(&curve.strokes));

    view! {
        <li>
            <p aria-hidden="true">
                <span class="curve-name">{name}</span>
                <span class="number">{now}</span>
                <span class="quiet">{beside}</span>
            </p>
            <svg
                class="curve"
                role="img"
                aria-label=words
                viewBox=format!("0 0 {} {}", PLOT.width, PLOT.height)
                preserveAspectRatio="none"
            >
                <path d=path />
            </svg>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_is_drawn_stroke_by_stroke_and_a_single_point_is_a_dot() {
        let strokes = [vec![[0.0, 10.0], [20.0, 12.5]], vec![[40.0, 8.0]]];

        assert_eq!(path_along(&strokes), "M0 10L20 12.5L20 12.5M40 8L40 8");
    }
}
