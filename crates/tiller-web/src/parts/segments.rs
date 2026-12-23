use leptos::prelude::*;

#[component]
pub fn Segments(
    #[prop(into)] label: Signal<String>,
    names: Vec<String>,
    #[prop(into)] selected: Signal<usize>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let segments = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let is_chosen = move || {
                if selected.get() == index {
                    "true"
                } else {
                    "false"
                }
            };

            view! {
                <button
                    type="button"
                    class="segment"
                    aria-pressed=is_chosen
                    on:click=move |_| on_choose.run(index)
                >
                    {name}
                </button>
            }
        })
        .collect_view();

    view! {
        <div class="segments" role="group" aria-label=label>
            {segments}
        </div>
    }
}
