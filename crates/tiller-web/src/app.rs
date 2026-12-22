use leptos::prelude::*;
use tiller_client::Page;

use crate::pages;

#[component]
pub fn App() -> impl IntoView {
    let theme = RwSignal::new(tiller_theme::default_theme());
    let page = RwSignal::new(Page::default());

    view! {
        <div class="shell" style=move || theme.read().css_variables()>
            <Sidebar page />
            <main class="page">
                <h1>{move || page.get().title()}</h1>
                {move || pages::view(page.get())}
            </main>
        </div>
    }
}

#[component]
fn Sidebar(page: RwSignal<Page>) -> impl IntoView {
    let links = Page::ALL.map(|entry| {
        view! {
            <button
                class="sidebar-link"
                aria-current=move || (page.get() == entry).then_some("page")
                on:click=move |_| page.set(entry)
            >
                {entry.title()}
            </button>
        }
    });

    view! { <nav class="sidebar" aria-label="Pages">{links}</nav> }
}
