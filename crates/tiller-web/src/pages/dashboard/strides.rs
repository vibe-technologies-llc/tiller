use leptos::prelude::*;
use tiller_client::{ChosenStride, Step, Stride, Strides};

use crate::{
    controls::ActionButton,
    link::{Link, expect_link},
    parts::{choice::Choice, fresh_id},
};

pub fn type_size(link: Link, chosen: RwSignal<ChosenStride>, text: String) {
    link.read(|session| chosen.update(|size| size.typed(text, session.printer())));
}

#[component]
pub fn StrideField(chosen: RwSignal<ChosenStride>) -> impl IntoView {
    let link = expect_link();
    let problem_id = fresh_id("problem");
    let label = chosen.read_untracked().strides().label;
    let names = chosen.read_untracked().strides().sizes();
    let none = names.len();

    view! {
        <div class="stride">
            <Choice
                label
                names
                chosen=move || chosen.read().ready().unwrap_or(none)
                on_choose=move |index| chosen.update(|size| size.pick(index))
            />
            <input
                class="text-field number"
                type="text"
                inputmode="decimal"
                autocomplete="off"
                aria-label=label
                aria-invalid=move || chosen.read().problem().map(|_| "true")
                aria-describedby=problem_id.clone()
                prop:value=move || chosen.read().text().to_owned()
                on:input=move |event| type_size(link, chosen, event_target_value(&event))
                on:blur=move |_| chosen.update(ChosenStride::tidy)
                on:keydown=move |event| match event.key().as_str() {
                    "Enter" => chosen.update(ChosenStride::tidy),
                    "Escape" if !event.shift_key() => chosen.update(ChosenStride::forget),
                    _ => {}
                }
            />
            <p class="field-problem" id=problem_id aria-live="polite">
                {move || chosen.read().problem().map(str::to_owned)}
            </p>
        </div>
    }
}

pub fn follow_the_stride(strides: Strides, chosen: RwSignal<ChosenStride>) -> Memo<Stride> {
    Memo::new(move |_| strides.of_size(chosen.read().stride().millimetres))
}

#[component]
pub fn StepButtons(strides: Strides, chosen: RwSignal<ChosenStride>) -> impl IntoView {
    let stride = follow_the_stride(strides, chosen);
    let step = move |way: fn(Stride) -> Step| {
        let step = Memo::new(move |_| way(stride.get()));

        view! {
            <ActionButton
                action=Signal::derive(move || step.get().action)
                label=Signal::derive(move || step.get().shown)
                spoken=Signal::derive(move || Some(step.get().spoken))
                held_back=move || chosen.read().problem().map(str::to_owned)
            />
        }
    };

    view! {
        {step(|stride| stride.back)}
        {step(|stride| stride.forth)}
    }
}
