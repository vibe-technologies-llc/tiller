use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable as _, IntoElement, Pixels,
    SharedString, Size, Window, div, prelude::*, px,
};
use tiller_client::{ChosenStride, Stride, Strides};

use crate::{
    connection::Connection,
    ui::{
        controls::{ActionButton, Controls},
        keys::{self, NUMBER_FIELD},
        parts::{
            choice::Choice,
            icon::Icon,
            text_field::{Lettering, TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const NARROWEST_WITH_A_UNIT: f32 = 80.0;
const READY: usize = 1;

pub struct StepButtons {
    pub back: Entity<ActionButton>,
    pub forth: Entity<ActionButton>,
}

pub struct StrideField {
    id: &'static str,
    chosen: ChosenStride,
    text: Entity<TextField>,
    connection: Entity<Connection>,
}

pub struct StrideChanged;

impl EventEmitter<StrideChanged> for StrideField {}

impl StepButtons {
    pub fn new(controls: &Controls, stride: &Stride, cx: &mut App) -> Self {
        let button =
            |step, cx: &mut App| cx.new(|cx| ActionButton::for_a_step(controls.clone(), step, cx));

        Self {
            back: button(&stride.back, cx),
            forth: button(&stride.forth, cx),
        }
    }

    pub fn drawn_as(self, back: Icon, forth: Icon, cx: &mut App) -> Self {
        for (button, icon) in [(&self.back, back), (&self.forth, forth)] {
            button.update(cx, |button, cx| button.draw_as(icon, cx));
        }

        self
    }

    pub fn follow(&self, stride: &Stride, problem: Option<&str>, cx: &mut App) {
        for (button, step) in [(&self.back, &stride.back), (&self.forth, &stride.forth)] {
            button.update(cx, |button, cx| {
                button.take(step, cx);
                button.hold_back(problem.map(|words| words.to_owned().into()), cx);
            });
        }
    }
}

impl StrideField {
    pub fn new(
        id: &'static str,
        strides: Strides,
        lettering: Lettering,
        controls: &Controls,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen = ChosenStride::usual(strides);
        let text = cx.new(|cx| {
            let mut text = TextField::new(chosen.strides().label, "", window, cx)
                .lettering(lettering)
                .taken_whole();

            text.set_text(chosen.text().to_owned(), cx);
            text
        });

        cx.subscribe(&text, |field, text, event, cx| match event {
            TextFieldEvent::Changed => {
                let typed = text.read(cx).text().to_owned();

                field.connection.read(cx).read(|session| {
                    field.chosen.typed(typed, session.printer());
                });
                Self::tell(cx);
            }

            TextFieldEvent::Submitted | TextFieldEvent::Left => {
                field.chosen.tidy();
                field.write(cx);
            }
        })
        .detach();

        Self {
            id,
            chosen,
            text,
            connection: controls.connection.clone(),
        }
    }

    pub fn stride(&self) -> &Stride {
        self.chosen.stride()
    }

    pub fn problem(&self) -> Option<&str> {
        self.chosen.problem()
    }

    fn pick(&mut self, ready: usize, cx: &mut Context<Self>) {
        self.chosen.pick(ready);
        self.write(cx);
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let shown = self.chosen.text().to_owned();

        self.text.update(cx, |text, cx| text.set_text(shown, cx));
        Self::tell(cx);
    }

    fn tell(cx: &mut Context<Self>) {
        cx.emit(StrideChanged);
        cx.notify();
    }
}

impl StrideField {
    pub fn entry(&self, size: Size<Pixels>, window: &Window, cx: &Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);
        let has_a_unit = size.width >= px(NARROWEST_WITH_A_UNIT);

        let rim = if self.problem().is_some() {
            skin.warning
        } else if self.text.focus_handle(cx).is_focused(window) {
            skin.accent
        } else {
            skin.border
        };

        div()
            .id(self.id)
            .key_context(NUMBER_FIELD)
            .on_action(cx.listener(|field, _: &keys::Dismiss, _, cx| {
                if field.problem().is_some() {
                    field.chosen.forget();
                    field.write(cx);
                } else {
                    cx.propagate();
                }
            }))
            .flex()
            .flex_none()
            .items_center()
            .w(size.width)
            .h(size.height)
            .pl(px(3.0))
            .pr(px(if has_a_unit { 22.0 } else { 3.0 }))
            .rounded(px(10.0))
            .border_1()
            .border_color(rim)
            .bg(skin.ground)
            .child(self.text.clone())
            .when(has_a_unit, |entry| {
                entry.child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .pl(px(4.0))
                        .text_color(skin.muted)
                        .child("mm"),
                )
            })
            .into_any_element()
    }

    pub fn ready_ones(&self, cx: &Context<Self>) -> AnyElement {
        let strides = self.chosen.strides();
        let picked = cx.entity();

        Choice::new(
            (self.id, READY),
            strides.label,
            strides.sizes(),
            self.chosen.ready().unwrap_or(strides.all.len()),
            move |ready, _, cx| picked.update(cx, |field, cx| field.pick(ready, cx)),
        )
        .beneath()
        .into_any_element()
    }
}

pub fn problem_of(field: &Entity<StrideField>, cx: &App) -> Option<impl IntoElement + use<>> {
    let skin = Skin::of(cx);
    let words = SharedString::from(field.read(cx).problem()?.to_owned());
    let selector = words.to_string();

    Some(
        div()
            .debug_selector(|| selector)
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_center()
            .text_color(skin.warning)
            .child(words),
    )
}
