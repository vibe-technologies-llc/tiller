use leptos::prelude::*;

use super::fresh_id;

#[component]
pub fn Choice(
    #[prop(into)] label: String,
    names: Vec<String>,
    chosen: RwSignal<usize>,
) -> impl IntoView {
    let label_id = fresh_id("choice");
    let group = fresh_id("group");
    let labelled_by = label_id.clone();

    let options = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            view! {
                <label class="option number">
                    <input
                        type="radio"
                        name=group.clone()
                        prop:checked=move || chosen.get() == index
                        on:change=move |_| chosen.set(index)
                    />
                    {name}
                </label>
            }
        })
        .collect_view();

    view! {
        <div class="choice" role="radiogroup" aria-labelledby=labelled_by>
            <span class="choice-label" id=label_id>
                {label}
            </span>
            <div class="options">{options}</div>
        </div>
    }
}
