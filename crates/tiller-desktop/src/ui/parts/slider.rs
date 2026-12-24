use std::rc::Rc;

use gpui::{
    App, Bounds, Context, DispatchPhase, FocusHandle, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render, Role, SharedString, Window,
    canvas, div, prelude::*, px, relative,
};
use tiller_client::Scale;

use crate::{
    connection::Answer,
    ui::{
        fonts::MONO,
        parts::{
            grip::{Grip, Gripped},
            sight::KeepsInSight as _,
        },
        skin::Skin,
    },
};

const THUMB: Pixels = px(20.0);
const LEAP: f64 = 10.0;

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
    grip: Grip,
    on_drag: Option<OnDrag>,
    bounds: Bounds<Pixels>,
    focus: FocusHandle,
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
            grip: Grip::new(on_release, cx),
            on_drag: None,
            bounds: Bounds::default(),
            focus: cx.focus_handle().tab_stop(true),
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

    pub fn while_dragged(self, on_drag: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        Self {
            on_drag: Some(Rc::new(on_drag)),
            ..self
        }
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

    fn head(&self, value: String, skin: Skin) -> impl IntoElement {
        div()
            .flex()
            .items_baseline()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(self.label.clone()),
            )
            .children(self.aside.clone().map(|aside| {
                div()
                    .font_family(MONO)
                    .text_size(px(12.0))
                    .text_color(skin.muted)
                    .child(aside)
            }))
            .child(div().font_family(MONO).child(value))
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
            .rounded(px(6.0))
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

        let reason_selector = format!("reason {}", self.label);

        div()
            .id("slider")
            .flex()
            .flex_col()
            .children(self.has_a_head.then(|| self.head(value, skin)))
            .child(track)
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
