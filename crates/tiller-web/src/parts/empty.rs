use leptos::prelude::*;

use super::icon::{Glyph, Icon};

#[component]
pub fn Empty(
    #[prop(into)] icon: Signal<Icon>,
    #[prop(into)] title: Signal<String>,
    #[prop(into)] words: Signal<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="empty">
            <Glyph icon />
            <h2>{title}</h2>
            <p>{words}</p>
            {children.map(|children| children())}
        </div>
    }
}
