use leptos::prelude::*;

use super::fresh_id;

#[component]
pub fn Card(
    #[prop(into)] title: Signal<String>,
    #[prop(optional, into)] tools: ViewFnOnce,
    children: Children,
) -> impl IntoView {
    let title_id = fresh_id("card");
    let labelled_by = title_id.clone();

    view! {
        <section class="card" aria-labelledby=labelled_by>
            <header class="card-head">
                <h2 id=title_id>{title}</h2>
                <div class="card-tools">{tools.run()}</div>
            </header>
            <div class="card-body">{children()}</div>
        </section>
    }
}
