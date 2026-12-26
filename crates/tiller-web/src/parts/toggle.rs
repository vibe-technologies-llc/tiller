use leptos::prelude::*;

use super::icon::{Glyph, Icon};

#[component]
pub fn Toggle(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] is_on: Signal<bool>,
    #[prop(into)] on_turn: Callback<bool>,
    #[prop(optional_no_strip)] described_by: Option<String>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="toggle"
            aria-pressed=move || if is_on.get() { "true" } else { "false" }
            aria-describedby=described_by
            on:click=move |_| on_turn.run(!is_on.get_untracked())
        >
            <Show when=move || is_on.get()>
                <Glyph icon=Icon::Check />
            </Show>
            <span>{label}</span>
        </button>
    }
}
