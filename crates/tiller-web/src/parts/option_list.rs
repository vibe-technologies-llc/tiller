use leptos::{html, prelude::*};

use super::fresh_id;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListedOption {
    pub label: String,
    pub note: Option<String>,
    pub refused: Option<String>,
}

#[component]
pub fn OptionList(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] options: Signal<Vec<ListedOption>>,
    #[prop(into)] chosen: Signal<Option<usize>>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let group = fresh_id("group");
    let label_id = fresh_id("options");
    let labelled_by = label_id.clone();
    let options = Memo::new(move |_| options.get());

    let option = move |(index, option): (usize, ListedOption)| {
        let radio = NodeRef::<html::Input>::new();
        let pressed = Trigger::new();
        let is_refused = option.refused.is_some();

        Effect::new(move |_| {
            pressed.track();

            let is_chosen = chosen.get() == Some(index);

            if let Some(radio) = radio.get() {
                radio.set_checked(is_chosen);
            }
        });

        view! {
            <label class="listed-option">
                <input
                    type="radio"
                    name=group.clone()
                    node_ref=radio
                    aria-disabled=is_refused.then_some("true")
                    on:change=move |_| {
                        if !is_refused {
                            on_choose.run(index);
                        }
                        pressed.notify();
                    }
                />
                <span class="listed-words">
                    <span>{option.label}</span>
                    <span class="listed-note">{option.refused.or(option.note)}</span>
                </span>
            </label>
        }
    };

    view! {
        <div class="field" role="radiogroup" aria-labelledby=labelled_by>
            <span class="choice-label" id=label_id>
                {label}
            </span>
            <div class="listed-options">
                {move || {
                    options.get().into_iter().enumerate().map(option.clone()).collect_view()
                }}
            </div>
        </div>
    }
}
