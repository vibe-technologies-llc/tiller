use leptos::prelude::*;

use super::fresh_id;

#[component]
pub fn Choice(
    #[prop(into)] label: Signal<String>,
    names: Vec<String>,
    #[prop(into)] chosen: Signal<usize>,
    #[prop(into)] on_choose: Callback<usize>,
    #[prop(optional)] is_segmented: bool,
) -> impl IntoView {
    let group = fresh_id("group");
    let option = if is_segmented {
        "segment"
    } else {
        "option number"
    };

    let options = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            view! {
                <label class=option>
                    <input
                        type="radio"
                        name=group.clone()
                        prop:checked=move || chosen.get() == index
                        on:change=move |_| on_choose.run(index)
                    />
                    {name}
                </label>
            }
        })
        .collect_view();

    if is_segmented {
        return view! {
            <div class="segments" role="radiogroup" aria-label=label>
                {options}
            </div>
        }
        .into_any();
    }

    let label_id = fresh_id("choice");
    let labelled_by = label_id.clone();

    view! {
        <div class="choice" role="radiogroup" aria-labelledby=labelled_by>
            <span class="choice-label" id=label_id>
                {label}
            </span>
            <div class="options">{options}</div>
        </div>
    }
    .into_any()
}
