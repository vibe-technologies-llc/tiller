use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, DispatchPhase, FocusHandle, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Role, SharedString, Task, Window,
    canvas, div, prelude::*, px, relative,
};
use tiller_client::{Hold, Scale};

use crate::{
    connection::{Answer, Outcome},
    ui::{fonts::MONO, skin::Skin},
};

const THUMB: Pixels = px(20.0);
const LEAP: f64 = 10.0;

type OnRelease = Box<dyn Fn(f64, &mut Window, &mut App) -> Option<Answer>>;

pub struct Slider {
    label: SharedString,
    unit: SharedString,
    scale: Scale,
    reported: f64,
    refused: Option<SharedString>,
    hold: Hold,
    bounds: Bounds<Pixels>,
    focus: FocusHandle,
    waiting: Task<()>,
    made: Instant,
    on_release: OnRelease,
}

impl Slider {
    pub fn new(
        label: impl Into<SharedString>,
        reported: f64,
        scale: Scale,
        unit: impl Into<SharedString>,
        on_release: impl Fn(f64, &mut Window, &mut App) -> Option<Answer> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            label: label.into(),
            unit: unit.into(),
            scale,
            reported,
            refused: None,
            hold: Hold::default(),
            bounds: Bounds::default(),
            focus: cx.focus_handle().tab_stop(true),
            waiting: Task::ready(()),
            made: cx.background_executor().now(),
            on_release: Box::new(on_release),
        }
    }

    pub fn refused(self, reason: impl Into<SharedString>) -> Self {
        Self {
            refused: Some(reason.into()),
            ..self
        }
    }

    pub fn report(&mut self, value: f64, cx: &mut Context<Self>) {
        if (self.reported - value).abs() > f64::EPSILON {
            self.reported = value;
            cx.notify();
        }
    }

    pub fn stretch(&mut self, scale: Scale, cx: &mut Context<Self>) {
        if self.scale != scale {
            self.scale = scale;
            cx.notify();
        }
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused != reason {
            self.refused = reason;
            cx.notify();
        }
    }

    fn drag(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Scale {
            lowest, highest, ..
        } = self.scale;
        let share = f64::from((x - self.bounds.left() - THUMB / 2.0) / self.room());

        let steps = ((highest - lowest) * share.clamp(0.0, 1.0) / self.scale.step).round();

        self.hold = Hold::Dragged(self.scale.stepped(lowest, steps));
        cx.notify();
    }

    fn room(&self) -> Pixels {
        (self.bounds.size.width - THUMB).max(px(1.0))
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Hold::Dragged(value) = self.hold {
            self.send(value, window, cx);
        }
    }

    fn send(&mut self, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.hold = Hold::Sent(value);
        self.waiting = Task::ready(());
        cx.notify();

        let slider = cx.weak_entity();

        window.defer(cx, move |window, cx| {
            let Some(slider) = slider.upgrade() else {
                return;
            };
            let on_release = slider.update(cx, |slider, _| {
                std::mem::replace(&mut slider.on_release, Box::new(|_, _, _| None))
            });
            let answer = on_release(value, window, cx);

            slider.update(cx, |slider, cx| {
                slider.on_release = on_release;
                slider.wait_for(answer, cx);
            });
        });
    }

    fn wait_for(&mut self, answer: Option<Answer>, cx: &mut Context<Self>) {
        self.waiting = cx.spawn(async move |this, cx| {
            let outcome = match answer {
                Some(answer) => answer.recv().await.unwrap_or(Outcome::Refused),
                None => Outcome::Refused,
            };

            let _the_slider_may_be_gone = this.update(cx, |slider, cx| {
                let now = slider.now(cx);

                match outcome {
                    Outcome::Done => slider.hold.taken(now),
                    Outcome::Refused => slider.hold.refused(),
                }

                cx.notify();
            });

            while let Ok(Some(left)) = this.update(cx, Self::settle) {
                cx.background_executor().timer(left).await;
            }
        });
    }

    fn settle(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let left = self.hold.settle(self.now(cx));

        cx.notify();
        left
    }

    fn now(&self, cx: &App) -> Duration {
        cx.background_executor().now().duration_since(self.made)
    }

    fn press_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.hold.shown(self.reported);

        let value = match event.keystroke.key.as_str() {
            "left" | "down" => self.scale.stepped(shown, -1.0),
            "right" | "up" => self.scale.stepped(shown, 1.0),
            "pagedown" => self.scale.stepped(shown, -LEAP),
            "pageup" => self.scale.stepped(shown, LEAP),
            "home" => self.scale.lowest,
            "end" => self.scale.highest,
            _ => return,
        };

        cx.stop_propagation();

        if self.refused.is_none() {
            self.send(value, window, cx);
        }
    }

    fn follow_the_pointer(slider: &gpui::Entity<Self>, window: &mut Window) {
        let moved = slider.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            let is_dragged = matches!(moved.read(cx).hold, Hold::Dragged(_));

            if phase == DispatchPhase::Bubble && is_dragged {
                moved.update(cx, |slider, cx| slider.drag(event.position.x, cx));
            }
        });

        let released = slider.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                released.update(cx, |slider, cx| slider.release(window, cx));
            }
        });
    }
}

impl Render for Slider {
    #[allow(clippy::cast_possible_truncation)]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let Scale {
            lowest,
            highest,
            step,
            ..
        } = self.scale;
        let shown = self.hold.shown(self.reported);

        let share = ((shown - lowest) / (highest - lowest)).clamp(0.0, 1.0) as f32;
        let is_refused = self.refused.is_some();
        let ink = if is_refused { skin.muted } else { skin.accent };
        let value = format!("{} {}", self.scale.show(shown), self.unit);
        let slider = cx.entity();
        let selector = self.label.to_string();

        let measure = canvas(
            {
                let slider = slider.clone();

                move |bounds, _, cx| slider.update(cx, |slider, _| slider.bounds = bounds)
            },
            move |_, (), window, _| Self::follow_the_pointer(&slider, window),
        )
        .absolute()
        .size_full();

        let track = div()
            .id("track")
            .debug_selector(|| selector)
            .track_focus(&self.focus)
            .role(Role::Slider)
            .aria_label(self.label.clone())
            .aria_value(value.clone())
            .aria_numeric_value(shown)
            .aria_min_numeric_value(lowest)
            .aria_max_numeric_value(highest)
            .aria_numeric_value_step(step)
            .relative()
            .flex()
            .items_center()
            .h(px(36.0))
            .rounded(px(6.0))
            .focus_visible(|track| skin.ring(track))
            .on_key_down(cx.listener(Self::press_key))
            .when(!is_refused, |track| {
                track.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|slider, event: &MouseDownEvent, _, cx| {
                        slider.drag(event.position.x, cx);
                    }),
                )
            })
            .child(measure)
            .child(bar().w_full().bg(skin.border))
            .child(
                div()
                    .absolute()
                    .left(px(0.0))
                    .right(THUMB)
                    .h_full()
                    .flex()
                    .items_center()
                    .child(bar().w(relative(share)).bg(ink))
                    .child(
                        div()
                            .absolute()
                            .left(relative(share))
                            .size(THUMB)
                            .rounded_full()
                            .border(px(5.0))
                            .border_color(ink)
                            .bg(skin.panel),
                    ),
            );

        div()
            .id("slider")
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(skin.muted)
                            .child(self.label.clone()),
                    )
                    .child(div().font_family(MONO).child(value)),
            )
            .child(track)
            .children(self.refused.clone().map(|reason| {
                div()
                    .text_size(px(13.0))
                    .text_color(skin.warning)
                    .child(reason)
            }))
    }
}

fn bar() -> gpui::Div {
    div().absolute().left_0().h(px(4.0)).rounded(px(2.0))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::ui::prepare;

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
            slider.send(70.0, window, cx);
        });
        window.run_until_parked();
        window.executor().advance_clock(LONG_ENOUGH_TO_REPORT);

        assert_eq!(
            slider.read_with(&window, |slider, _| slider.hold),
            Hold::Sent(70.0)
        );

        told.try_send(Outcome::Done).unwrap();
        window.run_until_parked();

        assert!(matches!(
            slider.read_with(&window, |slider, _| slider.hold),
            Hold::Taken { .. }
        ));

        window.executor().advance_clock(LONG_ENOUGH_TO_REPORT);
        window.run_until_parked();

        assert_eq!(
            slider.read_with(&window, |slider, _| slider.hold),
            Hold::Released
        );
    }
}
