use leptos::prelude::*;
pub use tiller_client::Icon;

#[component]
pub fn Glyph(#[prop(into)] icon: Signal<Icon>) -> impl IntoView {
    view! { <span class="glyph" aria-hidden="true" inner_html=move || icon.get().svg()></span> }
}
