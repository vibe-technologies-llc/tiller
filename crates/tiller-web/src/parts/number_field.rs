use leptos::{ev::KeyboardEvent, prelude::*};
use tiller_client::{Misfit, Scale};

use super::{button::IconButton, fresh_id, icon::Icon};

const LEAP: f64 = 10.0;

fn steps(key: &str) -> Option<f64> {
    match key {
        "ArrowUp" => Some(1.0),
        "ArrowDown" => Some(-1.0),
        "PageUp" => Some(LEAP),
        "PageDown" => Some(-LEAP),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Entry {
    value: Signal<f64>,
    scale: Signal<Scale>,
    typed: RwSignal<Option<String>>,
    misfit: RwSignal<Option<Misfit>>,
    on_change: Callback<f64>,
}

impl Entry {
    pub fn new(value: Signal<f64>, scale: Signal<Scale>, on_change: Callback<f64>) -> Self {
        Self {
            value,
            scale,
            typed: RwSignal::new(None),
            misfit: RwSignal::new(None),
            on_change,
        }
    }

    pub fn shown(self) -> String {
        self.typed
            .get()
            .unwrap_or_else(|| self.scale.get().show(self.value.get()))
    }

    pub fn take(self, text: String) {
        self.misfit.set(None);
        self.typed.set(Some(text));
    }

    pub fn forget(self) {
        self.typed.set(None);
        self.misfit.set(None);
    }

    pub fn settle(self) {
        let Some(text) = self.typed.get_untracked() else {
            return;
        };

        match self.scale.get_untracked().read(&text) {
            Ok(number) => {
                self.forget();
                self.on_change.run(number);
            }

            Err(problem) => self.misfit.set(Some(problem)),
        }
    }

    fn step(self, count: f64) {
        let scale = self.scale.get_untracked();
        let from = self
            .typed
            .get_untracked()
            .and_then(|text| scale.read(&text).ok())
            .unwrap_or_else(|| self.value.get_untracked());

        self.forget();
        self.on_change.run(scale.stepped(from, count));
    }

    fn take_key(self, event: &KeyboardEvent) {
        if let Some(count) = steps(&event.key()) {
            event.prevent_default();
            self.step(count);
        } else if event.key() == "Enter" {
            self.settle();
        } else if event.key() == "Escape" && self.typed.read_untracked().is_some() {
            event.prevent_default();
            self.forget();
        }
    }

    pub fn problem(self) -> Option<String> {
        self.misfit
            .get()
            .map(|misfit| self.scale.get().explain(misfit))
    }

    fn stopped_at(self, end: f64, misfit: Misfit) -> Option<String> {
        let is_there = (self.value.get() - end).abs() < f64::EPSILON;

        is_there.then(|| self.scale.get().explain(misfit))
    }
}

#[component]
pub fn NumberField(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<f64>,
    #[prop(into)] scale: Signal<Scale>,
    #[prop(optional, into)] unit: Signal<String>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_change: Callback<f64>,
) -> impl IntoView {
    let field_id = fresh_id("number");
    let problem_id = fresh_id("problem");
    let entry = Entry::new(value, scale, on_change);

    let on_key = move |event: KeyboardEvent| {
        if refused.read_untracked().is_none() {
            entry.take_key(&event);
        }
    };
    let at_the_bottom = move || entry.stopped_at(scale.get().lowest, Misfit::TooLow);
    let at_the_top = move || entry.stopped_at(scale.get().highest, Misfit::TooHigh);

    view! {
        <div class="field">
            <label for=field_id.clone()>{label}</label>
            <div class="number-field" data-misfit=move || entry.misfit.get().is_some()>
                <IconButton
                    label=move || format!("Lower {}", label.get())
                    icon=Icon::Minus
                    refused=move || refused.get().or_else(at_the_bottom)
                    on_press=move |()| entry.step(-1.0)
                />
                <input
                    id=field_id
                    class="number"
                    type="text"
                    inputmode="decimal"
                    autocomplete="off"
                    role="spinbutton"
                    aria-valuenow=move || scale.get().show(value.get())
                    aria-valuemin=move || scale.get().show(scale.get().lowest)
                    aria-valuemax=move || scale.get().show(scale.get().highest)
                    aria-invalid=move || entry.misfit.get().map(|_| "true")
                    aria-describedby=problem_id.clone()
                    readonly=move || refused.read().is_some()
                    prop:value=move || entry.shown()
                    on:input=move |event| entry.take(event_target_value(&event))
                    on:change=move |_| entry.settle()
                    on:keydown=on_key
                />
                <span class="unit">{unit}</span>
                <IconButton
                    label=move || format!("Raise {}", label.get())
                    icon=Icon::Plus
                    refused=move || refused.get().or_else(at_the_top)
                    on_press=move |()| entry.step(1.0)
                />
            </div>
            <p class="field-problem" id=problem_id aria-live="polite">
                {move || refused.get().or_else(|| entry.problem())}
            </p>
        </div>
    }
}
