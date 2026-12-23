use leptos::{ev::KeyboardEvent, prelude::*};
use tiller_client::{Hold, Scale};

use super::{fresh_id, say_once::SaidAbove};
use crate::{
    browser::uptime,
    link::{Link, Outcome, Sent, expect_link},
};

#[derive(Clone, Copy)]
pub struct Handle {
    hold: RwSignal<Hold>,
    sent: RwSignal<Option<Sent>>,
    outcome: Memo<Outcome>,
    refused: Signal<Option<String>>,
    on_release: Callback<f64, Option<Sent>>,
}

impl Handle {
    pub fn new(
        link: Link,
        refused: Signal<Option<String>>,
        on_release: Callback<f64, Option<Sent>>,
    ) -> Self {
        let sent = RwSignal::new(None);

        Self {
            hold: RwSignal::new(Hold::default()),
            sent,
            outcome: link.outcome(sent.into()),
            refused,
            on_release,
        }
    }

    pub fn of_a_switch(
        link: Link,
        refused: Signal<Option<String>>,
        on_turn: Callback<bool, Option<Sent>>,
    ) -> Self {
        Self::new(
            link,
            refused,
            Callback::new(move |value| on_turn.run(value > 0.0)),
        )
    }

    pub fn turn(self, is_on: bool) {
        self.release(as_a_value(is_on));
    }

    pub fn is_on(self, reported: bool) -> bool {
        self.shown(as_a_value(reported)) > 0.0
    }

    pub fn follow_the_answer(self) {
        Effect::new(move |_| self.heard());
    }

    pub fn drag(self, value: f64) {
        if self.may_move() {
            self.hold.set(Hold::Dragged(value));
        }
    }

    pub fn release(self, value: f64) {
        if !self.may_move() {
            return;
        }

        let ticket = self.on_release.run(value);

        self.hold.set(if ticket.is_some() {
            Hold::Sent(value)
        } else {
            Hold::Released
        });
        self.sent.set(ticket);
    }

    pub fn shown(self, reported: f64) -> f64 {
        self.hold.get().shown(reported)
    }

    fn may_move(self) -> bool {
        self.refused.read_untracked().is_none()
    }

    fn heard(self) {
        match self.outcome.get() {
            Outcome::Done => {
                self.hold.update(|hold| hold.taken(uptime()));
                self.settle();
            }

            Outcome::Refused => self.hold.update(Hold::refused),
            Outcome::Nothing | Outcome::Waiting => {}
        }
    }

    fn settle(self) {
        let left = self.hold.try_update(|hold| hold.settle(uptime())).flatten();

        if let Some(left) = left {
            set_timeout(move || self.settle(), left);
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        if !self.may_move() && event.key() != "Tab" {
            event.prevent_default();
        }
    }
}

fn as_a_value(is_on: bool) -> f64 {
    f64::from(u8::from(is_on))
}

#[component]
pub fn Slider(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<f64>,
    #[prop(into)] scale: Signal<Scale>,
    #[prop(optional, into)] unit: Signal<String>,
    #[prop(optional, into)] aside: Signal<Option<String>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_release: Callback<f64, Option<Sent>>,
) -> impl IntoView {
    let slider_id = fresh_id("slider");
    let reason_id = fresh_id("reason");
    let handle = Handle::new(expect_link(), refused, on_release);

    handle.follow_the_answer();

    let above = use_context::<SaidAbove>();
    let id_above = above.as_ref().map(|above| above.id().to_owned());
    let is_said_above = Memo::new(move |_| {
        above
            .as_ref()
            .is_some_and(|above| above.covers(refused.read().as_deref()))
    });
    let own_id = reason_id.clone();

    let described_by = move || match &id_above {
        Some(id) if is_said_above.get() => id.clone(),
        _ => own_id.clone(),
    };

    let shown = move || handle.shown(value.get());
    let text = move || {
        format!("{} {}", scale.get().show(shown()), unit.get())
            .trim_end()
            .to_owned()
    };
    let share = move || {
        let Scale {
            lowest, highest, ..
        } = scale.get();

        ((shown() - lowest) / (highest - lowest)).clamp(0.0, 1.0)
    };

    view! {
        <div class="field">
            <div class="slider-head">
                <label for=slider_id.clone()>{label}</label>
                <span class="slider-aside number">{aside}</span>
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
                    aria-describedby=described_by
                    aria-disabled=move || refused.read().is_some().then_some("true")
                    prop:value=move || shown().to_string()
                    on:keydown=move |event| handle.take_key(&event)
                    on:input:target=move |event| handle.drag(event.target().value_as_number())
                    on:change:target=move |event| handle.release(event.target().value_as_number())
                />
            </div>
            <p class="field-problem" id=reason_id>
                {move || (!is_said_above.get()).then(|| refused.get()).flatten()}
            </p>
        </div>
    }
}
