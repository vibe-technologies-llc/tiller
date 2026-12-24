use leptos::{
    ev::{FocusEvent, KeyboardEvent, MouseEvent},
    prelude::*,
};
use tiller_client::{Degrees, Scale, TypedTarget, Units};
use wasm_bindgen::JsCast as _;
use web_sys::{Event, HtmlInputElement};

use super::{button::IconButton, fresh_id, icon::Icon};
use crate::{
    browser::{uptime, wake_after},
    link::{Link, Outcome, Sent, expect_link},
};

#[derive(Clone, Copy)]
pub struct Entry {
    target: RwSignal<TypedTarget>,
    sent: RwSignal<Option<Sent>>,
    outcome: Memo<Outcome>,
    scale: Signal<Scale>,
    units: Signal<Units>,
    refused: Signal<Option<String>>,
    on_enter: Callback<f64, Option<Sent>>,
}

impl Entry {
    pub fn new(
        link: Link,
        scale: Signal<Scale>,
        refused: Signal<Option<String>>,
        on_enter: Callback<f64, Option<Sent>>,
    ) -> Self {
        let sent = RwSignal::new(None);

        Self {
            target: RwSignal::new(TypedTarget::default()),
            sent,
            outcome: link.outcome(sent.into()),
            scale,
            units: link.units(),
            refused,
            on_enter,
        }
    }

    fn degrees(self) -> Degrees {
        self.units.get().degrees
    }

    fn forget_when_the_unit_changes(self) {
        let degrees = Memo::new(move |_| self.degrees());

        Effect::watch(move || degrees.get(), move |_, _, _| self.forget(), false);
    }

    pub fn take(self, text: String) {
        self.target.update(|target| target.typed(text));
    }

    pub fn enter(self) {
        if self.refused.read_untracked().is_some() {
            return;
        }

        let scale = self.scale.get_untracked();
        let degrees = self.units.get_untracked().degrees;

        let Some(celsius) = self
            .target
            .try_update(|target| target.enter(scale, degrees))
            .flatten()
        else {
            return;
        };

        let ticket = self.on_enter.run(celsius);

        if ticket.is_some() {
            self.target.update(|target| target.sent(celsius));
        }

        self.sent.set(ticket);
    }

    pub fn text(self, reported: f64) -> String {
        self.target
            .read()
            .text(reported, self.scale.get(), self.degrees())
    }

    fn is_typed(self) -> bool {
        self.target.read().is_typed()
    }

    fn problem(self) -> Option<String> {
        self.target.read().problem(self.scale.get(), self.degrees())
    }

    fn forget(self) {
        self.target.update(TypedTarget::forget);
    }

    fn heard(self) {
        match self.outcome.get() {
            Outcome::Done => {
                self.target.update(|target| target.taken(uptime()));
                self.settle();
            }

            Outcome::Refused => self.target.update(TypedTarget::refused),
            Outcome::Nothing | Outcome::Waiting => {}
        }
    }

    fn settle(self) {
        let left = self
            .target
            .try_update(|target| target.settle(uptime()))
            .flatten();

        if let Some(left) = left {
            let _the_page_waits_for_it = wake_after(left, move || self.settle());
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        if event.key() == "Enter" && !event.repeat() {
            self.enter();
        } else if event.key() == "Escape" && self.target.read_untracked().is_typed() {
            event.prevent_default();
            self.forget();
        }
    }

    fn mark_all(self, event: &Event) {
        let field = event
            .target()
            .and_then(|target| target.dyn_into::<HtmlInputElement>().ok());

        if let Some(field) = field
            && !self.target.read_untracked().is_typed()
        {
            field.select();
        }
    }
}

#[component]
pub fn TargetField(
    #[prop(into)] name: Signal<String>,
    #[prop(into)] reported: Signal<f64>,
    #[prop(into)] scale: Signal<Scale>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_enter: Callback<f64, Option<Sent>>,
) -> impl IntoView {
    let problem_id = fresh_id("problem");
    let entry = Entry::new(expect_link(), scale, refused, on_enter);

    Effect::new(move |_| entry.heard());
    entry.forget_when_the_unit_changes();

    let text = Memo::new(move |_| entry.text(reported.get()));
    let has_a_problem = Memo::new(move |_| entry.problem().is_some());
    let is_waiting = move || entry.outcome.get() == Outcome::Waiting;

    view! {
        <div class="target">
            <div class="target-field" data-typed=move || entry.is_typed() data-misfit=has_a_problem>
                <input
                    class="number"
                    type="text"
                    inputmode="decimal"
                    enterkeyhint="done"
                    autocomplete="off"
                    placeholder=TypedTarget::WHEN_OFF
                    aria-label=move || {
                        format!("Target of {}, {}", name.get(), entry.degrees().sign())
                    }
                    aria-invalid=move || has_a_problem.get().then_some("true")
                    aria-describedby=problem_id.clone()
                    readonly=move || refused.read().is_some()
                    title=refused
                    prop:value=text
                    on:input=move |event| entry.take(event_target_value(&event))
                    on:keydown=move |event| entry.take_key(&event)
                    on:focus=move |event: FocusEvent| entry.mark_all(&event)
                    on:click=move |event: MouseEvent| entry.mark_all(&event)
                />
                <span class="unit" aria-busy=move || is_waiting().then_some("true")>
                    {move || entry.degrees().sign()}
                </span>
                <span class="target-enter">
                    <Show when=move || entry.is_typed()>
                        <IconButton
                            label=move || format!("Set {}", name.get())
                            icon=Icon::Check
                            refused
                            on_press=move |()| entry.enter()
                        />
                    </Show>
                </span>
            </div>
            <p class="field-problem" id=problem_id aria-live="polite">
                {move || entry.problem()}
            </p>
        </div>
    }
}
