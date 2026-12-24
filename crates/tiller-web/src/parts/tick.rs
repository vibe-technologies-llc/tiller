use leptos::prelude::*;

use super::fresh_id;

#[component]
pub fn Tick(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] is_on: Signal<bool>,
    #[prop(optional, into)] note: Signal<Option<String>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_tick: Callback<bool>,
) -> impl IntoView {
    let more_id = fresh_id("tick");
    let described_by = more_id.clone();
    let more = Memo::new(move |_| refused.get().or_else(|| note.get()));

    view! {
        <label class="tick">
            <input
                type="checkbox"
                prop:checked=is_on
                aria-disabled=move || refused.read().is_some().then_some("true")
                aria-describedby=move || more.read().is_some().then(|| described_by.clone())
                on:click=move |event| {
                    if refused.read_untracked().is_some() {
                        event.prevent_default();
                    }
                }
                on:change=move |event| on_tick.run(event_target_checked(&event))
            />
            <span class="tick-words">
                <span>{label}</span>
                <span class="quiet" id=more_id>
                    {more}
                </span>
            </span>
        </label>
    }
}
