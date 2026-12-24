use leptos::{html, prelude::*};

use super::fresh_id;

#[component]
pub fn Choice(
    #[prop(into)] label: Signal<String>,
    names: Vec<String>,
    #[prop(into)] chosen: Signal<usize>,
    #[prop(into)] on_choose: Callback<usize>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(optional, into)] refused_ones: Signal<Vec<usize>>,
    #[prop(optional)] is_segmented: bool,
) -> impl IntoView {
    let group = fresh_id("group");
    let pressed = Trigger::new();
    let option = if is_segmented {
        "segment"
    } else if names.iter().any(|name| name.contains(char::is_alphabetic)) {
        "option"
    } else {
        "option number"
    };

    let options = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let radio = NodeRef::<html::Input>::new();

            Effect::new(move |_| {
                pressed.track();

                let is_chosen = chosen.get() == index;

                if let Some(radio) = radio.get() {
                    radio.set_checked(is_chosen);
                }
            });

            view! {
                <label class=option>
                    <input
                        type="radio"
                        name=group.clone()
                        node_ref=radio
                        aria-disabled=move || {
                            let is_refused = refused.read().is_some()
                                || refused_ones.read().contains(&index);

                            is_refused.then_some("true")
                        }
                        on:change=move |_| {
                            if refused.read_untracked().is_none()
                                && !refused_ones.read_untracked().contains(&index)
                            {
                                on_choose.run(index);
                            }
                            pressed.notify();
                        }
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
