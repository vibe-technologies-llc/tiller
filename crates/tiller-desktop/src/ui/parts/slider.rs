use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Div, Entity, FocusHandle, Focusable as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Render, Role, SharedString, Stateful, Window, canvas, div, prelude::*, px, relative,
};
use tiller_client::{Misfit, Scale};

use crate::{
    connection::Answer,
    ui::{
        fonts::EvenFigures as _,
        keys::{self, NUMBER_FIELD},
        parts::{
            grip::{Grip, Gripped},
            sight::KeepsInSight as _,
            text_field::{Lettering, TextField, TextFieldEvent},
            tooltip::Tooltip,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const THUMB: Pixels = px(20.0);
const LEAP: f64 = 10.0;
const TYPED: f32 = 76.0;
const NAME: f32 = 96.0;

type OnDrag = Rc<dyn Fn(f64, &mut Window, &mut App)>;

pub struct Slider {
    label: SharedString,
    unit: SharedString,
    aside: Option<SharedString>,
    scale: Scale,
    reported: f64,
    refused: Option<SharedString>,
    said_above: Option<SharedString>,
    has_a_head: bool,
    is_named_as_a_thing: bool,
    is_in_one_line: bool,
    grip: Grip,
    on_drag: Option<OnDrag>,
    bounds: Bounds<Pixels>,
    focus: FocusHandle,
    typed: Option<Typed>,
}

struct Typed {
    text: Entity<TextField>,
    misfit: Option<Misfit>,
}

impl Gripped for Slider {
    fn grip(&mut self) -> &mut Grip {
        &mut self.grip
    }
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
            aside: None,
            scale,
            reported,
            refused: None,
            said_above: None,
            has_a_head: true,
            is_named_as_a_thing: false,
            is_in_one_line: false,
            grip: Grip::new(on_release, cx),
            on_drag: None,
            bounds: Bounds::default(),
            focus: cx.focus_handle().tab_stop(true),
            typed: None,
        }
    }

    pub fn refused(self, reason: impl Into<SharedString>) -> Self {
        Self {
            refused: Some(reason.into()),
            ..self
        }
    }

    pub fn without_a_head(self) -> Self {
        Self {
            has_a_head: false,
            ..self
        }
    }

    pub fn named_as_a_thing(self) -> Self {
        Self {
            is_named_as_a_thing: true,
            ..self
        }
    }

    pub fn while_dragged(self, on_drag: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_drag: Some(Rc::new(on_drag)),
            ..self
        }
    }

    pub fn stand_in_one_line(&mut self, is_in_one_line: bool, cx: &mut Context<Self>) -> bool {
        let has_changed = self.is_in_one_line != is_in_one_line;

        if has_changed {
            self.is_in_one_line = is_in_one_line;
            cx.notify();
        }

        has_changed
    }

    pub fn report(&mut self, value: f64, cx: &mut Context<Self>) {
        if (self.reported - value).abs() > f64::EPSILON {
            self.reported = value;
            cx.notify();
        }
    }

    pub fn note(&mut self, aside: Option<SharedString>, cx: &mut Context<Self>) {
        if self.aside != aside {
            self.aside = aside;
            cx.notify();
        }
    }

    pub fn stretch(&mut self, scale: Scale, cx: &mut Context<Self>) {
        if self.scale != scale {
            self.scale = scale;
            cx.notify();
        }
    }

    pub fn measure_in(&mut self, unit: String, cx: &mut Context<Self>) {
        if self.unit != unit {
            self.unit = unit.into();
            cx.notify();
        }
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused != reason {
            self.refused = reason;
            cx.notify();
        }
    }

    pub fn say_above(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.said_above != reason {
            self.said_above = reason;
            cx.notify();
        }
    }

    fn own_reason(&self) -> Option<SharedString> {
        self.refused
            .clone()
            .filter(|reason| self.said_above.as_ref() != Some(reason))
    }

    fn begin_to_type(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.refused.is_some() || !self.has_a_head {
            return;
        }

        let shown = self.scale.show(self.grip.shown(self.reported));
        let text = cx.new(|cx| {
            let mut text =
                TextField::new(self.label.clone(), "", window, cx).lettering(Lettering::Figures);

            text.set_text(shown, cx);
            text.choose_all(cx);
            text
        });

        cx.subscribe_in(&text, window, |slider, _, event, window, cx| match event {
            TextFieldEvent::Changed => {
                if let Some(typed) = &mut slider.typed {
                    typed.misfit = None;
                    cx.notify();
                }
            }

            TextFieldEvent::Submitted => slider.enter(window, cx),

            TextFieldEvent::Left => {
                slider.typed = None;
                cx.notify();
            }
        })
        .detach();

        spend_the_key_down(window, cx);
        window.focus(&text.focus_handle(cx), cx);
        self.typed = Some(Typed { text, misfit: None });
        cx.notify();
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typed) = &mut self.typed else {
            return;
        };

        match self.scale.read(typed.text.read(cx).text()) {
            Ok(value) if self.refused.is_none() => {
                let value = self.scale.rounded(value);

                self.stop_typing(window, cx);
                self.grip.send(value, window, cx);
            }

            Ok(_) => self.stop_typing(window, cx),

            Err(misfit) => {
                typed.misfit = Some(misfit);
                cx.notify();
            }
        }
    }

    fn stop_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typed = None;
        spend_the_key_down(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn figure(&self, value: String, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let is_refused = self.refused.is_some();
        let selector = format!("value of {}", self.label);
        let figure = div()
            .id("figure")
            .debug_selector(|| selector)
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .h(px(30.0))
            .min_w(px(TYPED))
            .px(px(10.0))
            .rounded(px(10.0))
            .border_1()
            .even_figures();

        let Some(typed) = &self.typed else {
            return figure
                .when(is_refused, |figure| {
                    figure.border_color(skin.clear()).text_color(skin.muted)
                })
                .when(!is_refused, |figure| {
                    figure
                        .border_color(skin.border)
                        .bg(skin.ground)
                        .cursor_text()
                        .hover(|figure| figure.border_color(skin.muted))
                        .on_click(cx.listener(|slider, _, window, cx| {
                            slider.begin_to_type(window, cx);
                        }))
                })
                .child(value)
                .into_any_element();
        };

        let unit_selector = format!("unit of {}", self.label);

        figure
            .w(px(TYPED))
            .key_context(NUMBER_FIELD)
            .on_action(cx.listener(|slider, _: &keys::Dismiss, window, cx| {
                slider.stop_typing(window, cx);
            }))
            .bg(skin.ground)
            .border_color(if typed.misfit.is_some() {
                skin.warning
            } else {
                skin.accent
            })
            .child(typed.text.clone())
            .child(
                div()
                    .debug_selector(|| unit_selector)
                    .flex_none()
                    .whitespace_nowrap()
                    .pl(px(4.0))
                    .text_color(skin.muted)
                    .child(self.unit.clone()),
            )
            .into_any_element()
    }

    fn misfit(&self) -> Option<SharedString> {
        let misfit = self.typed.as_ref()?.misfit?;

        Some(self.scale.explain(misfit).into())
    }

    fn name(&self, skin: Skin) -> Stateful<Div> {
        div()
            .id("name")
            .min_w_0()
            .truncate()
            .when(!self.is_named_as_a_thing, |name| {
                name.text_size(px(13.0)).text_color(skin.muted)
            })
            .tooltip(Tooltip::build(self.label.clone(), None))
            .child(self.label.clone())
    }

    fn aside(&self, skin: Skin) -> Option<Div> {
        if let Some(misfit) = self.misfit() {
            let selector = format!("misfit {}", self.label);

            return Some(
                div()
                    .debug_selector(|| selector)
                    .flex_none()
                    .text_size(px(13.0))
                    .text_color(skin.warning)
                    .child(misfit),
            );
        }

        self.aside.clone().map(|aside| {
            div()
                .flex_none()
                .even_figures()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .child(aside)
        })
    }

    fn head(&self, value: String, skin: Skin, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(self.name(skin).flex_1())
            .children(self.aside(skin))
            .child(self.figure(value, skin, cx))
    }

    fn around(
        &self,
        track: impl IntoElement,
        value: String,
        skin: Skin,
        cx: &Context<Self>,
    ) -> Div {
        if self.is_in_one_line {
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(self.name(skin).flex_none().w(px(NAME)))
                .child(div().flex_1().min_w_0().child(track))
                .children(self.aside(skin))
                .child(self.figure(value, skin, cx))
        } else {
            div()
                .flex()
                .flex_col()
                .children(self.has_a_head.then(|| self.head(value, skin, cx)))
                .child(track)
        }
    }

    fn drag(&mut self, x: Pixels, window: &Window, cx: &mut Context<Self>) {
        let Scale {
            lowest, highest, ..
        } = self.scale;
        let share = f64::from((x - self.bounds.left() - THUMB / 2.0) / self.room());

        let steps = ((highest - lowest) * share.clamp(0.0, 1.0) / self.scale.step).round();

        let value = self.scale.stepped(lowest, steps);
        let is_new = self.grip.dragged() != Some(value);

        self.grip.drag(value);
        cx.notify();

        if let Some(on_drag) = self.on_drag.clone().filter(|_| is_new) {
            window.defer(cx, move |window, cx| on_drag(value, window, cx));
        }
    }

    fn room(&self) -> Pixels {
        (self.bounds.size.width - THUMB).max(px(1.0))
    }

    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(value) = self.grip.dragged() {
            self.grip.send(value, window, cx);
        }
    }

    fn press_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.grip.shown(self.reported);

        let value = match event.keystroke.key.as_str() {
            "left" | "down" => self.scale.stepped(shown, -1.0),
            "right" | "up" => self.scale.stepped(shown, 1.0),
            "pagedown" => self.scale.stepped(shown, -LEAP),
            "pageup" => self.scale.stepped(shown, LEAP),
            "home" => self.scale.lowest,
            "end" => self.scale.highest,

            "enter" => {
                cx.stop_propagation();
                self.begin_to_type(window, cx);
                return;
            }

            _ => return,
        };

        cx.stop_propagation();

        if self.refused.is_none() {
            self.grip.send(value, window, cx);
        }
    }

    fn follow_the_pointer(slider: &gpui::Entity<Self>, window: &mut Window) {
        let moved = slider.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            let is_dragged = moved.read(cx).grip.dragged().is_some();

            if phase == DispatchPhase::Bubble && is_dragged {
                moved.update(cx, |slider, cx| slider.drag(event.position.x, window, cx));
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
        let shown = self.grip.shown(self.reported);

        let share = ((shown - lowest) / (highest - lowest)).clamp(0.0, 1.0) as f32;
        let is_refused = self.refused.is_some();
        let ink = if is_refused { skin.muted } else { skin.accent };
        let value = format!("{} {}", self.scale.show(shown), self.unit)
            .trim_end()
            .to_owned();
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
            .keeps_in_sight(&self.focus)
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
            .rounded(px(10.0))
            .focus_visible(|track| skin.ring(track))
            .on_key_down(cx.listener(Self::press_key))
            .when_some(self.refused.clone(), |track, reason| {
                track.aria_disabled(true).aria_description(reason)
            })
            .when(!is_refused, |track| {
                track.cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|slider, event: &MouseDownEvent, window, cx| {
                        slider.drag(event.position.x, window, cx);
                    }),
                )
            })
            .child(measure)
            .child(bar().w_full().bg(skin.hover))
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

        let reason_selector = format!("reason {}", self.label);

        div()
            .id("slider")
            .flex()
            .flex_col()
            .child(self.around(track, value, skin, cx))
            .children(self.own_reason().map(|reason| {
                div()
                    .debug_selector(|| reason_selector)
                    .text_size(px(13.0))
                    .text_color(skin.warning)
                    .child(reason)
            }))
    }
}

fn bar() -> gpui::Div {
    div().absolute().left_0().h(px(4.0)).rounded(px(2.0))
}
