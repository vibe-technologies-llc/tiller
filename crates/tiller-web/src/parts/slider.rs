use std::time::Duration;

use leptos::prelude::*;
use tiller_client::Scale;

use super::fresh_id;
use crate::link::{Outcome, Sent, expect_link};

const UNTIL_THE_PRINTER_REPORTS: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Hold {
    #[default]
    Released,
    Dragged(f64),
    Sent(f64),
}

impl Hold {
    fn shown(self, reported: f64) -> f64 {
        match self {
            Self::Released => reported,
            Self::Dragged(value) | Self::Sent(value) => value,
        }
    }

    fn let_go(self) -> Self {
        match self {
            Self::Sent(_) => Self::Released,
            Self::Released | Self::Dragged(_) => self,
        }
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

    let let_go_of = move |sent: Hold| {
        if hold.get_untracked() == sent {
            hold.set(sent.let_go());
        }
    };

    Effect::new(move |_| match outcome.get() {
        Outcome::Done => {
            let sent = hold.get_untracked();

            set_timeout(move || let_go_of(sent), UNTIL_THE_PRINTER_REPORTS);
        }

        Outcome::Refused => let_go_of(hold.get_untracked()),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn is(left: f64, right: f64) -> bool {
        (left - right).abs() < f64::EPSILON
    }

    #[test]
    fn the_hand_wins_while_it_drags_and_the_printer_once_it_has_answered() {
        let reported = 30.0;

        assert!(is(Hold::Released.shown(reported), 30.0));
        assert!(is(Hold::Dragged(70.0).shown(reported), 70.0));
        assert!(is(Hold::Sent(70.0).shown(reported), 70.0));
        assert!(is(Hold::Sent(70.0).let_go().shown(reported), 30.0));
        assert_eq!(Hold::Dragged(80.0).let_go(), Hold::Dragged(80.0));
    }
}
