use leptos::prelude::*;

use super::icon::{Glyph, Icon};

#[component]
pub fn SearchField(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_type: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="search-field" role="search">
            <Glyph icon=Icon::Search />
            <input
                class="search"
                type="search"
                aria-label=label
                placeholder=label
                autocomplete="off"
                autocapitalize="off"
                spellcheck="false"
                prop:value=value
                on:input=move |event| on_type.run(event_target_value(&event))
            />
        </div>
    }
}
