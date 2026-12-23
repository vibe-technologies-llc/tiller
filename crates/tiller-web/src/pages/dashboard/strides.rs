use leptos::prelude::*;
use tiller_client::{Step, Stride, Strides};

use crate::controls::ActionButton;

#[component]
pub fn StepButtons(strides: Strides, chosen: RwSignal<usize>) -> impl IntoView {
    let all = StoredValue::new(strides.all);

    let step = move |way: fn(Stride) -> Step| {
        let step = Memo::new(move |_| all.with_value(|all| way(all[chosen.get()].clone())));

        view! {
            <ActionButton
                action=Signal::derive(move || step.get().action)
                label=Signal::derive(move || step.get().shown)
                spoken=Signal::derive(move || Some(step.get().spoken))
            />
        }
    };

    view! {
        {step(|stride| stride.back)}
        {step(|stride| stride.forth)}
    }
}
