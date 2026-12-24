use leptos::prelude::*;
use tiller_client::{Colouring, Legend, LegendEntry, ShownViewer, Viewer};

use super::Seen;
use crate::parts::{choice::Choice, toggle::Toggle};

#[component]
pub fn LegendList(seen: Seen, shown: Memo<Option<ShownViewer>>) -> impl IntoView {
    let legend = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map_or_default(|shown| shown.legend.clone())
    });
    let shows_all = Memo::new(move |_| shown.read().as_ref().is_none_or(|shown| shown.shows_all));
    let colouring = Memo::new(move |_| {
        let colouring = seen.viewer.read().colouring();

        Colouring::ALL
            .into_iter()
            .position(|known| known == colouring)
            .unwrap_or_default()
    });
    let shows_moves = Memo::new(move |_| seen.viewer.read().shows_moves());

    view! {
        <div class="viewer-colours">
            <Choice
                label=Colouring::LABEL
                names=Colouring::NAMES.map(str::to_owned).to_vec()
                chosen=colouring
                on_choose=move |index: usize| {
                    seen.change(|viewer| viewer.colour_by(Colouring::ALL[index]));
                }
                is_segmented=true
            />
            <ul class="viewer-legend">
                {move || {
                    legend
                        .get()
                        .entries
                        .into_iter()
                        .map(|entry| view! { <Entry seen entry is_alone=!shows_all.get() /> })
                        .collect_view()
                }}
            </ul>
            <p class="quiet viewer-hint">{Legend::SHOW_ALONE}</p>
            <div class="toggles">
                <Toggle
                    label=Viewer::MOVES
                    is_on=shows_moves
                    on_turn=move |shows| seen.change(|viewer| viewer.show_moves(shows))
                />
            </div>
        </div>
    }
}

#[component]
fn Entry(seen: Seen, entry: LegendEntry, is_alone: bool) -> impl IntoView {
    let LegendEntry {
        key,
        name,
        share,
        hue,
        is_shown,
    } = entry;

    view! {
        <li>
            <button
                type="button"
                class="viewer-kind"
                data-faint=!is_shown
                aria-pressed=if is_alone && is_shown { "true" } else { "false" }
                on:click=move |_| seen.change(|viewer| viewer.show_alone(key))
            >
                <span class="viewer-hue" style=format!("background:{}", hue.css())></span>
                <span>{name}</span>
                <span class="number quiet">{share}</span>
            </button>
        </li>
    }
}
