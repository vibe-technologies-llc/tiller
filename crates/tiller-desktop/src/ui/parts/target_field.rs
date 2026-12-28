use std::time::{Duration, Instant};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, SharedString, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{Degrees, Scale, TypedTarget};

use crate::{
    connection::{Answer, Outcome},
    ui::{
        keys::{self, NUMBER_FIELD},
        parts::{
            button::Button,
            icon::Icon,
            text_field::{Lettering, TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

type OnEnter = Box<dyn Fn(f64, &mut App) -> Option<Answer>>;

pub struct TargetField {
    name: SharedString,
    reported: f64,
    scale: Scale,
    degrees: Degrees,
    refused: Option<SharedString>,
    target: TypedTarget,
    text: Entity<TextField>,
    is_waiting: bool,
    waiting: Task<()>,
    made: Instant,
    on_enter: OnEnter,
}

impl Focusable for TargetField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl TargetField {
    pub fn new(
        name: impl Into<SharedString>,
        reported: f64,
        scale: Scale,
        on_enter: impl Fn(f64, &mut App) -> Option<Answer> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = name.into();
        let label = format!("Target of {name}");
        let text = cx.new(|cx| {
            TextField::new(label, TypedTarget::WHEN_OFF, window, cx)
                .lettering(Lettering::Figures)
                .taken_whole()
        });

        cx.subscribe(&text, |field, text, event, cx| match event {
            TextFieldEvent::Changed => {
                field.target.typed(text.read(cx).text().to_owned());
                cx.notify();
            }

            TextFieldEvent::Submitted => field.enter(cx),
            TextFieldEvent::Left => {}
        })
        .detach();

        let mut field = Self {
            name,
            reported,
            scale,
            degrees: Degrees::default(),
            refused: None,
            target: TypedTarget::default(),
            text,
            is_waiting: false,
            waiting: Task::ready(()),
            made: cx.background_executor().now(),
            on_enter: Box::new(on_enter),
        };

        field.write(cx);
        field
    }

    pub fn report(&mut self, reported: f64, cx: &mut Context<Self>) {
        if (self.reported - reported).abs() > f64::EPSILON {
            self.reported = reported;
            self.write(cx);
        }
    }

    pub fn measure_in(&mut self, degrees: Degrees, cx: &mut Context<Self>) {
        if self.degrees != degrees {
            self.degrees = degrees;
            self.forget(cx);
        }
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused != reason {
            self.text
                .update(cx, |text, cx| text.fix(reason.is_some(), cx));
            self.refused = reason;
            cx.notify();
        }
    }

    pub fn has_a_problem(&self) -> bool {
        self.problem().is_some()
    }

    fn problem(&self) -> Option<String> {
        self.target.problem(self.scale, self.degrees)
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let shown = self.target.text(self.reported, self.scale, self.degrees);

        self.text.update(cx, |text, cx| text.set_text(shown, cx));
        cx.notify();
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        if self.refused.is_some() {
            return;
        }

        let Some(celsius) = self.target.enter(self.scale, self.degrees) else {
            cx.notify();
            return;
        };

        if let Some(answer) = (self.on_enter)(celsius, cx) {
            self.target.sent(celsius);
            self.wait_for(answer, cx);
        }

        self.write(cx);
    }

    fn forget(&mut self, cx: &mut Context<Self>) {
        self.target.forget();
        self.write(cx);
    }

    fn wait_for(&mut self, answer: Answer, cx: &mut Context<Self>) {
        self.is_waiting = true;
        self.waiting = cx.spawn(async move |this, cx| {
            let outcome = answer.recv().await.unwrap_or(Outcome::Refused);

            let _the_field_may_be_gone = this.update(cx, |field, cx| {
                let now = field.now(cx);

                match outcome {
                    Outcome::Done => field.target.taken(now),
                    Outcome::Refused => field.target.refused(),
                }

                field.is_waiting = false;
                field.write(cx);
            });

            while let Ok(Some(left)) = this.update(cx, Self::settle) {
                cx.background_executor().timer(left).await;
            }
        });
    }

    fn settle(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let left = self.target.settle(self.now(cx));

        self.write(cx);
        left
    }

    fn now(&self, cx: &App) -> Duration {
        cx.background_executor().now().duration_since(self.made)
    }
}

impl Render for TargetField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.text.focus_handle(cx).is_focused(window);
        let is_typed = self.target.is_typed();
        let is_off = self.text.read(cx).text().is_empty() && !is_focused;
        let problem = self.problem();

        let rim = if problem.is_some() {
            skin.warning
        } else if is_focused || is_typed {
            skin.accent
        } else {
            skin.border
        };
        let unit = if self.is_waiting {
            skin.accent
        } else {
            skin.muted
        };
        let unit_selector = format!("unit of {}", self.name);

        let field = cx.entity();
        let enter = Button::icon_only("enter", format!("Set {}", self.name), Icon::Check)
            .refused(self.refused.clone())
            .on_press(move |_, cx| field.update(cx, Self::enter));

        div()
            .id("target-field")
            .key_context(NUMBER_FIELD)
            .flex()
            .flex_col()
            .w_full()
            .on_action(cx.listener(|field, _: &keys::Dismiss, _, cx| {
                if field.target.is_typed() {
                    field.forget(cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(36.0))
                    .pl(px(8.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(rim)
                    .bg(skin.ground)
                    .child(self.text.clone())
                    .child(
                        div()
                            .debug_selector(|| unit_selector)
                            .flex_none()
                            .whitespace_nowrap()
                            .min_w(px(22.0))
                            .pl(px(6.0))
                            .text_color(unit)
                            .when(!is_off, |unit| unit.child(self.degrees.sign())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(36.0))
                            .h(px(34.0))
                            .flex()
                            .items_center()
                            .when(is_typed, |room| room.child(enter)),
                    ),
            )
            .children(problem.map(|words| {
                div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(skin.warning)
                    .child(words)
            }))
    }
}
