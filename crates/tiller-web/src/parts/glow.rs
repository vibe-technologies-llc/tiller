use leptos::prelude::*;

#[component]
pub fn Glow(#[prop(into)] glow: Signal<Option<[u8; 3]>>) -> impl IntoView {
    let colour = move || {
        glow.get()
            .map(|[red, green, blue]| format!("--glow:rgb({red} {green} {blue})"))
    };

    view! {
        <span
            class="glow"
            data-lit=move || glow.get().is_some()
            style=colour
            aria-hidden="true"
        ></span>
    }
}
