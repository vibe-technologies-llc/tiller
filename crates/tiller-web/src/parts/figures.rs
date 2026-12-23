use leptos::prelude::*;
use tiller_client::Figure;

#[component]
pub fn Figures(#[prop(into)] figures: Signal<Vec<Figure>>) -> impl IntoView {
    let shown = move || {
        figures
            .get()
            .into_iter()
            .map(|Figure { label, value, note }| {
                view! {
                    <div>
                        <dt>{label}</dt>
                        <dd>
                            <span class="figure number">{value}</span>
                            <span class="figure-note">{note}</span>
                        </dd>
                    </div>
                }
            })
            .collect_view()
    };

    view! { <dl class="stats">{shown}</dl> }
}
