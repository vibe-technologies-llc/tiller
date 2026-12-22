use leptos::prelude::*;
use tiller_client::Page;

pub fn view(page: Page) -> impl IntoView {
    view! { <p class="unbuilt">{page.title()} " is not built yet."</p> }
}
