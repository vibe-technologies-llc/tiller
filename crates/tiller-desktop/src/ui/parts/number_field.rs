use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, SharedString,
    Window, div, prelude::*, px,
};
use tiller_client::{Misfit, Scale};

use crate::ui::{
    keys::{self, NUMBER_FIELD},
    parts::{
        button::Button,
        icon::Icon,
        text_field::{Lettering, TextField, TextFieldEvent},
    },
    skin::Skin,
};

const LEAP: f64 = 10.0;

pub struct Settled(pub f64);

pub struct NumberField {
    label: SharedString,
    unit: SharedString,
    scale: Scale,
    value: f64,
    refused: Option<SharedString>,
    misfit: Option<Misfit>,
    is_typed: bool,
    text: Entity<TextField>,
}

impl EventEmitter<Settled> for NumberField {}

impl Focusable for NumberField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl NumberField {
    pub fn new(
        label: impl Into<SharedString>,
        value: f64,
        scale: Scale,
        unit: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let label = label.into();
        let text = cx.new(|cx| {
            let mut text =
                TextField::new(label.clone(), "", window, cx).lettering(Lettering::Figures);

            text.set_text(scale.show(value), cx);
            text
        });

        cx.subscribe(&text, |field, _, event, cx| match event {
            TextFieldEvent::Changed => {
                field.is_typed = true;
                field.misfit = None;
                cx.notify();
            }

            TextFieldEvent::Submitted | TextFieldEvent::Left => field.settle(cx),
        })
        .detach();

        Self {
            label,
            unit: unit.into(),
            scale,
            value,
            refused: None,
            misfit: None,
            is_typed: false,
            text,
        }
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused == reason {
            return;
        }

        self.text
            .update(cx, |text, cx| text.fix(reason.is_some(), cx));
        self.refused = reason;
        cx.notify();
    }

    pub fn report(&mut self, value: f64, scale: Scale, cx: &mut Context<Self>) {
        let is_as_shown = (self.value - value).abs() < f64::EPSILON && self.scale == scale;

        if is_as_shown {
            return;
        }

        self.value = value;
        self.scale = scale;

        if self.is_typed {
            cx.notify();
        } else {
            self.forget(cx);
        }
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        if !self.is_typed {
            return;
        }

        match self.scale.read(self.text.read(cx).text()) {
            Ok(value) => self.take(value, cx),

            Err(misfit) => {
                self.misfit = Some(misfit);
                cx.notify();
            }
        }
    }

    fn step(&mut self, count: f64, cx: &mut Context<Self>) {
        if self.refused.is_some() {
            return;
        }

        let typed = self
            .is_typed
            .then(|| self.scale.read(self.text.read(cx).text()).ok())
            .flatten();

        self.take(self.scale.stepped(typed.unwrap_or(self.value), count), cx);
    }

    fn take(&mut self, value: f64, cx: &mut Context<Self>) {
        self.value = value;
        self.forget(cx);
        cx.emit(Settled(value));
    }

    fn forget(&mut self, cx: &mut Context<Self>) {
        let shown = self.scale.show(self.value);

        self.text.update(cx, |text, cx| text.set_text(shown, cx));
        self.is_typed = false;
        self.misfit = None;
        cx.notify();
    }

    fn stopped_at(&self, end: f64, misfit: Misfit) -> Option<SharedString> {
        let is_there = (self.value - end).abs() < f64::EPSILON;

        self.refused
            .clone()
            .or_else(|| is_there.then(|| self.scale.explain(misfit).into()))
    }
}

impl Render for NumberField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.text.focus_handle(cx).is_focused(window);
        let problem = self
            .refused
            .clone()
            .or_else(|| Some(self.scale.explain(self.misfit?).into()));

        let rim = if self.misfit.is_some() {
            skin.warning
        } else if is_focused {
            skin.accent
        } else {
            skin.border
        };

        let lower = Button::icon_only("lower", format!("Lower {}", self.label), Icon::Minus)
            .refused(self.stopped_at(self.scale.lowest, Misfit::TooLow))
            .on_press(pressed(cx, -1.0));
        let raise = Button::icon_only("raise", format!("Raise {}", self.label), Icon::Plus)
            .refused(self.stopped_at(self.scale.highest, Misfit::TooHigh))
            .on_press(pressed(cx, 1.0));
        let unit_selector = format!("unit of {}", self.label);

        div()
            .id("number-field")
            .key_context(NUMBER_FIELD)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .on_action(cx.listener(|field, _: &keys::Next, _, cx| field.step(-1.0, cx)))
            .on_action(cx.listener(|field, _: &keys::Previous, _, cx| field.step(1.0, cx)))
            .on_action(cx.listener(|field, _: &keys::NextPage, _, cx| field.step(-LEAP, cx)))
            .on_action(cx.listener(|field, _: &keys::PreviousPage, _, cx| field.step(LEAP, cx)))
            .on_action(cx.listener(|field, _: &keys::Dismiss, _, cx| {
                if field.is_typed {
                    field.forget(cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(self.label.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .max_w(px(240.0))
                    .h(px(38.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(rim)
                    .bg(skin.ground)
                    .child(lower)
                    .child(self.text.clone())
                    .child(
                        div()
                            .debug_selector(|| unit_selector)
                            .flex_none()
                            .whitespace_nowrap()
                            .min_w(px(32.0))
                            .pl(px(6.0))
                            .pr(px(4.0))
                            .text_color(skin.muted)
                            .child(self.unit.clone()),
                    )
                    .child(raise),
            )
            .children(problem.map(|words: SharedString| {
                div()
                    .text_size(px(13.0))
                    .text_color(skin.warning)
                    .child(words)
            }))
    }
}

fn pressed(
    cx: &mut Context<NumberField>,
    count: f64,
) -> impl Fn(&mut Window, &mut gpui::App) + 'static + use<> {
    let field = cx.entity();

    move |_, cx| field.update(cx, |field, cx| field.step(count, cx))
}
