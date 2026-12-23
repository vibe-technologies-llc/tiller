use leptos::prelude::*;
use tiller_client::Ranked;

use super::toned;

#[component]
pub fn Ranking(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] ranked: Signal<Vec<Ranked>>,
) -> impl IntoView {
    let rows = move || {
        ranked
            .get()
            .into_iter()
            .map(|one| {
                let share = format!("width:{:.1}%", one.share.clamp(0.0, 1.0) * 100.0);

                view! {
                    <li class="ranked" data-tone=one.tone.map(toned)>
                        <span class="ranked-name">{one.name}</span>
                        <span class="number">{one.value}</span>
                        <span class="ranked-bar" aria-hidden="true">
                            <span style=share></span>
                        </span>
                        <span class="ranked-note">{one.note}</span>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <ol class="ranking" aria-label=label>
            {rows}
        </ol>
    }
}
