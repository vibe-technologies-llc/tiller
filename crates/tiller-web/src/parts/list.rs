use leptos::prelude::*;

use super::icon::{Glyph, Icon};

#[component]
pub fn List(#[prop(into)] label: Signal<String>, children: Children) -> impl IntoView {
    view! {
        <ul class="list" aria-label=label>
            {children()}
        </ul>
    }
}

#[component]
pub fn Row(
    #[prop(into)] title: Signal<String>,
    #[prop(optional, into)] icon: Option<Icon>,
    #[prop(optional, into)] words: Signal<Option<String>>,
    #[prop(optional, into)] value: Signal<Option<String>>,
    #[prop(optional, into)] is_selected: Signal<bool>,
    #[prop(optional, into)] on_press: Option<Callback<()>>,
) -> impl IntoView {
    let inside = view! {
        {icon.map(|icon| view! { <Glyph icon /> })}
        <span class="row-text">
            <span class="row-title">{title}</span>
            {move || words.get().map(|words| view! { <span class="row-words">{words}</span> })}
        </span>
        {move || value.get().map(|value| view! { <span class="number">{value}</span> })}
    };

    let row = match on_press {
        Some(on_press) => view! {
            <button
                type="button"
                class="row"
                aria-current=move || is_selected.get().then_some("true")
                on:click=move |_| on_press.run(())
            >
                {inside}
            </button>
        }
        .into_any(),

        None => view! { <div class="row">{inside}</div> }.into_any(),
    };

    view! { <li>{row}</li> }
}
