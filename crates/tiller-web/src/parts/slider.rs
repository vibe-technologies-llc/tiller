use leptos::prelude::*;
use tiller_client::{Hold, Scale};

use super::fresh_id;
use crate::{
    browser::uptime,
    link::{Outcome, Sent, expect_link},
};

fn settle(hold: RwSignal<Hold>) {
    let left = hold.try_update(|hold| hold.settle(uptime())).flatten();

    if let Some(left) = left {
        set_timeout(move || settle(hold), left);
    }
}

#[component]
pub fn Slider(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<f64>,
    #[prop(into)] scale: Signal<Scale>,
    #[prop(optional, into)] unit: Signal<String>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_release: Callback<f64, Option<Sent>>,
) -> impl IntoView {
    let link = expect_link();
    let slider_id = fresh_id("slider");
    let reason_id = fresh_id("reason");
    let hold = RwSignal::new(Hold::default());
    let sent = RwSignal::new(None::<Sent>);

    let outcome = link.outcome(sent.into());

    Effect::new(move |_| match outcome.get() {
        Outcome::Done => {
            hold.update(|hold| hold.taken(uptime()));
            settle(hold);
        }

        Outcome::Refused => hold.update(Hold::refused),
        Outcome::Nothing | Outcome::Waiting => {}
    });

    let shown = move || hold.get().shown(value.get());
    let text = move || format!("{} {}", scale.get().show(shown()), unit.get());
    let share = move || {
        let Scale {
            lowest, highest, ..
        } = scale.get();

        ((shown() - lowest) / (highest - lowest)).clamp(0.0, 1.0)
    };
    let number = |text: String| text.parse::<f64>().ok();

    view! {
        <div class="field">
            <div class="slider-head">
                <label for=slider_id.clone()>{label}</label>
                <output class="number" for=slider_id.clone()>
                    {text}
                </output>
            </div>
            <div class="slider-box" style=move || format!("--share:{:.4}", share())>
                <div class="slider-track"></div>
                <div class="slider-done"></div>
            <input
                id=slider_id
                class="slider"
                type="range"
                min=move || scale.get().lowest
                max=move || scale.get().highest
                step=move || scale.get().step
                aria-valuetext=text
                aria-describedby=reason_id.clone()
                disabled=move || refused.read().is_some()
                prop:value=move || shown().to_string()
                on:input=move |event| {
                    if let Some(value) = number(event_target_value(&event)) {
                        hold.set(Hold::Dragged(value));
                    }
                }
                on:change=move |event| {
                    if let Some(value) = number(event_target_value(&event)) {
                        let ticket = on_release.run(value);
                        hold.set(if ticket.is_some() { Hold::Sent(value) } else { Hold::Released });
                        sent.set(ticket);
                    }
                }
            />
            </div>
            <p class="field-problem" id=reason_id>
                {refused}
            </p>
        </div>
    }
}
