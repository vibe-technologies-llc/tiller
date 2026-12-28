use leptos::prelude::*;

use super::{fresh_id, slider::Handle, tooltip::Tipped};
use crate::link::{Sent, expect_link};

#[component]
pub fn Switch(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] is_on: Signal<bool>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_turn: Callback<bool>,
    #[prop(optional, into)] aside: ViewFn,
) -> impl IntoView {
    let reason_id = fresh_id("reason");
    let described_by = reason_id.clone();

    view! {
        <Tipped
            text=refused
            id=reason_id
            children=move |tip| {
                let press = move |_| {
                    if refused.read_untracked().is_some() {
                        tip.show();
                    } else {
                        on_turn.run(!is_on.get_untracked());
                    }
                };

                view! {
                    <button
                        type="button"
                        class="switch"
                        role="switch"
                        aria-checked=move || if is_on.get() { "true" } else { "false" }
                        aria-disabled=move || refused.read().is_some().then_some("true")
                        aria-describedby=move || {
                            refused.read().is_some().then(|| described_by.clone())
                        }
                        on:click=press
                    >
                        <span>{label}</span>
                        {move || aside.run()}
                        <span class="switch-state" aria-hidden="true">
                            {move || if is_on.get() { "on" } else { "off" }}
                        </span>
                        <span class="switch-track" aria-hidden="true"></span>
                    </button>
                }
                    .into_any()
            }
        />
    }
}

#[component]
pub fn HeldSwitch(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] is_on: Signal<bool>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_turn: Callback<bool, Option<Sent>>,
    #[prop(optional, into)] aside: ViewFn,
) -> impl IntoView {
    let handle = Handle::of_a_switch(expect_link(), refused, on_turn);

    handle.follow_the_answer();

    view! {
        <Switch
            label
            is_on=move || handle.is_on(is_on.get())
            refused
            on_turn=move |is_on| handle.turn(is_on)
            aside
        />
    }
}
