use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{App, Context, Task, Window};
use tiller_client::Hold;

use crate::connection::{Answer, Outcome};

pub type OnRelease = Rc<dyn Fn(f64, &mut Window, &mut App) -> Option<Answer>>;

pub struct Grip {
    hold: Hold,
    waiting: Task<()>,
    made: Instant,
    on_release: OnRelease,
}

pub trait Gripped: Sized + 'static {
    fn grip(&mut self) -> &mut Grip;
}

impl Grip {
    pub fn new(
        on_release: impl Fn(f64, &mut Window, &mut App) -> Option<Answer> + 'static,
        cx: &App,
    ) -> Self {
        Self {
            hold: Hold::default(),
            waiting: Task::ready(()),
            made: cx.background_executor().now(),
            on_release: Rc::new(on_release),
        }
    }

    pub fn shown(&self, reported: f64) -> f64 {
        self.hold.shown(reported)
    }

    pub fn dragged(&self) -> Option<f64> {
        match self.hold {
            Hold::Dragged(value) => Some(value),
            _ => None,
        }
    }

    pub fn drag(&mut self, value: f64) {
        self.hold = Hold::Dragged(value);
    }

    pub fn send<V: Gripped>(&mut self, value: f64, window: &Window, cx: &mut Context<V>) {
        self.hold = Hold::Sent(value);
        self.waiting = Task::ready(());
        cx.notify();

        let held = cx.weak_entity();
        let on_release = Rc::clone(&self.on_release);

        window.defer(cx, move |window, cx| {
            let answer = on_release(value, window, cx);

            let _the_view_may_be_gone = held.update(cx, |held, cx| {
                held.grip().waiting = wait_for(answer, cx);
            });
        });
    }

    fn heard(&mut self, outcome: Outcome, now: Duration) {
        match outcome {
            Outcome::Done => self.hold.taken(now),
            Outcome::Refused => self.hold.refused(),
        }
    }

    fn age(&self, cx: &App) -> Duration {
        cx.background_executor().now().duration_since(self.made)
    }
}

fn wait_for<V: Gripped>(answer: Option<Answer>, cx: &Context<V>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let outcome = match answer {
            Some(answer) => answer.recv().await.unwrap_or(Outcome::Refused),
            None => Outcome::Refused,
        };

        let _the_view_may_be_gone = this.update(cx, |held, cx| {
            let now = held.grip().age(cx);

            held.grip().heard(outcome, now);
            cx.notify();
        });

        while let Ok(Some(left)) = this.update(cx, settle) {
            cx.background_executor().timer(left).await;
        }
    })
}

fn settle<V: Gripped>(held: &mut V, cx: &mut Context<V>) -> Option<Duration> {
    let now = held.grip().age(cx);
    let left = held.grip().hold.settle(now);

    cx.notify();
    left
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, TestBackgroundExecutorExt as _};
    use tiller_client::Scale;

    use super::*;
    use crate::ui::{parts::slider::Slider, prepare};

    const PERCENT: Scale = Scale {
        lowest: 0.0,
        highest: 100.0,
        step: 1.0,
        decimals: 0,
    };
    const REPORTED: f64 = 30.0;
    const LONG_ENOUGH_TO_REPORT: Duration = Duration::from_secs(1);

    #[gpui::test]
    fn a_value_sent_stays_until_the_printer_answered_and_had_time_to_report(
        cx: &mut TestAppContext,
    ) {
        let (told, answer) = async_channel::bounded(1);

        cx.update(prepare);

        let (slider, mut window) = cx.add_window_view(|_, cx| {
            let released = move |_, _: &mut Window, _: &mut App| Some(answer.clone());

            Slider::new("Fan", REPORTED, PERCENT, "%", released, cx)
        });

        slider.update_in(&mut window, |slider, window, cx| {
            slider.grip().send(70.0, window, cx);
        });
        window.run_until_parked();
        window.executor().advance_clock(LONG_ENOUGH_TO_REPORT);

        assert_eq!(
            slider.update(&mut window, |slider, _| slider.grip().hold),
            Hold::Sent(70.0)
        );

        told.try_send(Outcome::Done).unwrap();
        window.run_until_parked();

        assert!(matches!(
            slider.update(&mut window, |slider, _| slider.grip().hold),
            Hold::Taken { .. }
        ));

        window.executor().advance_clock(LONG_ENOUGH_TO_REPORT);
        window.run_until_parked();

        assert_eq!(
            slider.update(&mut window, |slider, _| slider.grip().hold),
            Hold::Released
        );
    }
}
