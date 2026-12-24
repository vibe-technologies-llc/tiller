use leptos::prelude::*;
use tiller_client::{SensorRow, SensorTrace};

use super::temperatures::colour_of;
use crate::parts::plot::path_along;

#[component]
pub fn SensorList(#[prop(into)] rows: Signal<Vec<SensorRow>>) -> impl IntoView {
    let keys = Memo::new(move |_| {
        rows.read()
            .iter()
            .map(|row| row.key.clone())
            .collect::<Vec<_>>()
    });
    let is_there = Memo::new(move |_| !keys.read().is_empty());

    view! {
        <Show when=move || is_there.get()>
            <ul class="sensors" aria-label=SensorRow::TITLE>
                <For each=move || keys.get() key=Clone::clone let(key)>
                    <SensorLine key rows />
                </For>
            </ul>
        </Show>
    }
}

#[component]
fn SensorLine(key: String, rows: Signal<Vec<SensorRow>>) -> impl IntoView {
    let row = Memo::new(move |_| rows.read().iter().find(|row| row.key == key).cloned());
    let of =
        move |look: fn(&SensorRow) -> String| Memo::new(move |_| row.read().as_ref().map(look));
    let name = of(|row| row.name.clone());
    let value = of(|row| row.value.clone());
    let room = Memo::new(move |_| row.read().as_ref().map_or(0, |row| row.room));
    let line = Memo::new(move |_| row.read().as_ref().and_then(|row| row.line));
    let is_silent = Memo::new(move |_| row.read().as_ref().is_some_and(|row| row.is_silent));
    let is_old = Memo::new(move |_| row.read().as_ref().is_some_and(|row| row.is_old));
    let trace = Memo::new(move |_| row.read().as_ref().and_then(|row| row.trace.clone()));
    let has_trace = Memo::new(move |_| trace.read().is_some());

    view! {
        <li class="sensor" data-silent=is_silent data-old=is_old>
            <span class="swatch" style=move || line.get().map(colour_of)></span>
            <span class="sensor-name" title=name>
                {name}
            </span>
            <span class="sensor-value number" style=move || format!("min-width:{}ch", room.get())>
                {value}
            </span>
            <Show when=move || has_trace.get()>
                <Spark trace />
            </Show>
        </li>
    }
}

#[component]
fn Spark(trace: Memo<Option<SensorTrace>>) -> impl IntoView {
    let path = Memo::new(move |_| {
        trace
            .read()
            .as_ref()
            .map(|trace| path_along(&trace.strokes))
    });
    let words = Memo::new(move |_| trace.read().as_ref().map(|trace| trace.words.clone()));
    let range = Memo::new(move |_| trace.read().as_ref().map(|trace| trace.range.clone()));
    let view_box = format!("0 0 {} {}", SensorRow::TRACE.width, SensorRow::TRACE.height);

    view! {
        <div class="sensor-trace">
            <svg
                class="curve"
                role="img"
                aria-label=words
                viewBox=view_box
                preserveAspectRatio="none"
            >
                <path d=path />
            </svg>
            <span class="sensor-range number" aria-hidden="true">
                {range}
            </span>
        </div>
    }
}
