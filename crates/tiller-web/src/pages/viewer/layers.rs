use leptos::prelude::*;
use tiller_client::{ShownViewer, Viewer};

use super::Seen;
use crate::parts::{button::IconButton, icon::Icon, toggle::Toggle};

#[component]
pub fn LayerControls(seen: Seen, shown: Memo<Option<ShownViewer>>) -> impl IntoView {
    let layer = seen.follow(|_, viewer| viewer.layer());
    let top = Memo::new(move |_| seen.viewer.read().layers().saturating_sub(1));

    let read = move |look: fn(&ShownViewer) -> String| {
        Memo::new(move |_| shown.read().as_ref().map_or_default(look))
    };
    let words = read(|shown| shown.layer.clone());
    let printed = read(|shown| shown.printed.clone().unwrap_or_default());
    let can_follow = Memo::new(move |_| shown.read().as_ref().is_some_and(|one| one.can_follow));
    let follows = Memo::new(move |_| shown.read().as_ref().is_some_and(|one| one.follows));

    let share = move || {
        #[allow(clippy::cast_precision_loss)]
        let share = layer.get() as f64 / top.get().max(1) as f64;

        share
    };
    let at = |is_there: bool, words: &str| (!is_there).then(|| words.to_owned());

    view! {
        <div class="viewer-layers">
            <div class="viewer-layer-line">
                <IconButton
                    label=Viewer::LAYER_DOWN
                    icon=Icon::Minus
                    refused=Signal::derive(move || at(layer.get() > 0, Viewer::AT_THE_BOTTOM))
                    on_press=move |()| seen.change(|viewer| viewer.descend(1))
                />
                <div class="slider-box" style=move || format!("--share:{:.4}", share())>
                    <div class="slider-track"></div>
                    <div class="slider-done"></div>
                    <input
                        class="slider"
                        type="range"
                        min="0"
                        max=move || top.get()
                        step="1"
                        aria-label=Viewer::LAYER
                        aria-valuetext=words
                        prop:value=move || layer.get().to_string()
                        on:input:target=move |event| {
                            if let Ok(layer) = event.target().value().parse() {
                                seen.change(|viewer| viewer.go_to(layer));
                            }
                        }
                    />
                </div>
                <IconButton
                    label=Viewer::LAYER_UP
                    icon=Icon::Plus
                    refused=Signal::derive(move || {
                        at(layer.get() < top.get(), Viewer::AT_THE_TOP)
                    })
                    on_press=move |()| seen.change(|viewer| viewer.climb(1))
                />
            </div>
            <div class="viewer-layer-words">
                <output class="number">
                    {words}
                </output>
                <span class="number quiet">{printed}</span>
                <Show when=move || can_follow.get()>
                    <Toggle
                        label=Viewer::FOLLOW
                        is_on=follows
                        on_turn=move |follows| seen.change(|viewer| viewer.follow(follows))
                    />
                </Show>
            </div>
        </div>
    }
}
