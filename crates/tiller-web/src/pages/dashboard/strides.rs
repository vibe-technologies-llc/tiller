use leptos::prelude::*;
use tiller_client::{ChosenStride, Step, Stride, Strides};

use crate::{
    controls::ActionButton,
    link::{Link, expect_link},
    parts::{choice::Choice, icon::Icon},
};

pub fn type_size(link: Link, chosen: RwSignal<ChosenStride>, text: String) {
    link.read(|session| chosen.update(|size| size.typed(text, session.printer())));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Forth,
}

impl Way {
    fn of(self, stride: Stride) -> Step {
        match self {
            Self::Back => stride.back,
            Self::Forth => stride.forth,
        }
    }
}

#[component]
pub fn SizeField(
    chosen: RwSignal<ChosenStride>,
    #[prop(into)] problem_id: String,
    #[prop(optional)] with_unit: bool,
) -> impl IntoView {
    let link = expect_link();
    let label = chosen.read_untracked().strides().label;

    view! {
        <div class="size-field" data-misfit=move || chosen.read().problem().map(|_| "true")>
            <input
                class="number"
                type="text"
                inputmode="decimal"
                autocomplete="off"
                aria-label=label
                aria-invalid=move || chosen.read().problem().map(|_| "true")
                aria-describedby=problem_id
                prop:value=move || chosen.read().text().to_owned()
                on:input=move |event| type_size(link, chosen, event_target_value(&event))
                on:blur=move |_| chosen.update(ChosenStride::tidy)
                on:keydown=move |event| match event.key().as_str() {
                    "Enter" => chosen.update(ChosenStride::tidy),
                    "Escape" if !event.shift_key() => chosen.update(ChosenStride::forget),
                    _ => {}
                }
            />
            {with_unit.then(|| view! { <span class="unit" aria-hidden="true">"mm"</span> })}
        </div>
    }
}

#[component]
pub fn ReadySizes(chosen: RwSignal<ChosenStride>) -> impl IntoView {
    let label = chosen.read_untracked().strides().label;
    let names = chosen.read_untracked().strides().sizes();
    let none = names.len();

    view! {
        <div class="ready-sizes">
            <Choice
                label
                names
                chosen=move || chosen.read().ready().unwrap_or(none)
                on_choose=move |index| chosen.update(|size| size.pick(index))
            />
        </div>
    }
}

#[component]
pub fn SizeProblem(chosen: RwSignal<ChosenStride>, #[prop(into)] id: String) -> impl IntoView {
    view! {
        <p class="field-problem size-problem" id=id aria-live="polite">
            {move || chosen.read().problem().map(str::to_owned)}
        </p>
    }
}

pub fn follow_the_stride(strides: Strides, chosen: RwSignal<ChosenStride>) -> Memo<Stride> {
    Memo::new(move |_| strides.of_size(chosen.read().stride().millimetres))
}

#[component]
pub fn StepButton(
    strides: Strides,
    chosen: RwSignal<ChosenStride>,
    way: Way,
    #[prop(optional)] icon: Option<Icon>,
) -> impl IntoView {
    let stride = follow_the_stride(strides, chosen);
    let step = Memo::new(move |_| way.of(stride.get()));

    view! {
        <ActionButton
            action=Signal::derive(move || step.get().action)
            label=Signal::derive(move || step.get().shown)
            spoken=Signal::derive(move || Some(step.get().spoken))
            icon=Signal::stored(icon)
            held_back=move || chosen.read().problem().map(str::to_owned)
        />
    }
}
