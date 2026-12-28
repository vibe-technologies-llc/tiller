use gpui::{
    App, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render, SharedString, Window, div,
    prelude::*, px, size,
};
use tiller_client::{Action, DashboardCard, Dial, Readiness, Strides, Tuning};

use super::{
    ONE_LINE_FROM, old_tag, quiet_note,
    strides::{StepButtons, StrideField, problem_of},
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        parts::{
            button::Look, card::Card, room::follow_the_width, slider::Slider, text_field::Lettering,
        },
        skin::Skin,
    },
};

const ENTRY: f32 = 104.0;
const ROW: f32 = 36.0;

pub struct ExtrudeAndTuneCard {
    readiness: Watch<SharedString>,
    shared: Watch<Option<SharedString>>,
    is_old: Watch<bool>,
    length: Entity<StrideField>,
    filament: StepButtons,
    z_offset: Watch<SharedString>,
    offset_stride: Entity<StrideField>,
    offset_steps: StepButtons,
    clear: Entity<ActionButton>,
    can_be_kept: Watch<bool>,
    keep: Entity<ActionButton>,
    tunings: Vec<Tuned>,
    #[cfg(test)]
    pub times_drawn: usize,
}

struct Tuned {
    dial: Watch<Dial>,
    refused: Watch<Option<SharedString>>,
    slider: Entity<Slider>,
}

impl ExtrudeAndTuneCard {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let mut field = |id, strides, cx: &mut Context<Self>| {
            let field = cx
                .new(|cx| StrideField::new(id, strides, Lettering::Figures, controls, window, cx));

            cx.subscribe(&field, |card, _, _, cx| card.follow_the_strides(cx))
                .detach();
            field
        };

        let length = field("filament", Strides::of_filament(), cx);
        let offset_stride = field("z-offset", Strides::of_the_z_offset(), cx);

        cx.observe_self(Self::pass_on).detach();

        let mut card = Self {
            readiness: Watch::new(connection, Feed::Printer, cx, |session| {
                Readiness::to_extrude(session).to_string().into()
            }),
            shared: Watch::new(connection, Feed::Printer, cx, |session| {
                Tuning::shared_refusal(session).map(Into::into)
            }),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            filament: StepButtons::new(controls, &length.read(cx).stride().clone(), cx),
            length,
            z_offset: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().printer.shown_z_offset().into()
            }),
            offset_steps: StepButtons::new(controls, &offset_stride.read(cx).stride().clone(), cx),
            offset_stride,
            clear: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::SetZOffset(0.0), Look::Bare, cx)
                    .named("Clear", "Clear the Z offset")
            }),
            can_be_kept: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().printer.has_an_offset_to_keep()
            }),
            keep: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::KeepZOffset, Look::Bare, cx)
                    .named("Keep", "Keep the Z offset")
            }),
            tunings: Tuning::ALL
                .map(|tuning| Tuned::of(tuning, controls, cx))
                .into(),
            #[cfg(test)]
            times_drawn: 0,
        };

        card.pass_on(cx);
        card
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let shared = self.shared.get().clone();

        for Tuned {
            dial,
            refused,
            slider,
        } in &self.tunings
        {
            let dial = *dial.get();
            let refused = refused.get().clone();

            slider.update(cx, |slider, cx| {
                slider.report(dial.value, cx);
                slider.stretch(dial.scale, cx);
                slider.refuse(refused, cx);
                slider.say_above(shared.clone(), cx);
            });
        }
    }

    #[cfg(test)]
    pub fn z_offset(&self) -> String {
        self.z_offset.get().to_string()
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_in_one_line = width >= px(ONE_LINE_FROM);
        let mut has_changed = false;

        for Tuned { slider, .. } in &self.tunings {
            has_changed |= slider.update(cx, |slider, cx| {
                slider.stand_in_one_line(is_in_one_line, cx)
            });
        }

        if has_changed {
            cx.notify();
        }
    }

    fn follow_the_strides(&mut self, cx: &mut Context<Self>) {
        for (buttons, field) in [
            (&self.filament, &self.length),
            (&self.offset_steps, &self.offset_stride),
        ] {
            let field = field.read(cx);
            let stride = field.stride().clone();
            let problem = field.problem().map(str::to_owned);

            buttons.follow(&stride, problem.as_deref(), cx);
        }

        cx.notify();
    }
}

fn stepper(
    steps: &StepButtons,
    field: &Entity<StrideField>,
    window: &Window,
    cx: &mut Context<ExtrudeAndTuneCard>,
) -> Div {
    let half = |button: &Entity<ActionButton>| div().flex_1().min_w_0().child(button.clone());
    let (entry, ready_ones) = field.update(cx, |field, cx| {
        (
            field.entry(size(px(ENTRY), px(ROW)), window, cx),
            field.ready_ones(cx),
        )
    });

    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(half(&steps.back))
                .child(entry)
                .child(half(&steps.forth)),
        )
        .child(ready_ones)
        .children(problem_of(field, cx))
}

impl Tuned {
    fn of(tuning: Tuning, controls: &Controls, cx: &mut Context<ExtrudeAndTuneCard>) -> Self {
        let connection = &controls.connection;
        let dial = Watch::new(connection, Feed::Printer, cx, move |session| {
            tuning.dial(session)
        });
        let refused = Watch::new(connection, Feed::Printer, cx, move |session| {
            tuning.refusal(session).map(Into::into)
        });

        let Dial { value, scale, unit } = *dial.get();
        let pressed = connection.clone();
        let release = move |percent, _: &mut Window, cx: &mut App| {
            pressed.update(cx, |connection, cx| {
                connection.press(&tuning.set_to(percent), cx)
            })
        };

        Self {
            dial,
            refused,
            slider: cx.new(|cx| Slider::new(tuning.label(), value, scale, unit, release, cx)),
        }
    }
}

impl Render for ExtrudeAndTuneCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let is_old = *self.is_old.get();

        let shared = self.shared.get().clone();
        let filament = stepper(&self.filament, &self.length, window, cx);

        let offset_now = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Z offset"),
            )
            .child(
                div()
                    .flex_none()
                    .even_figures()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(18.0))
                    .when(is_old, |offset| offset.text_color(skin.muted))
                    .child(self.z_offset.get().clone()),
            )
            .child(self.clear.clone())
            .when(*self.can_be_kept.get(), |offset| {
                offset.child(self.keep.clone())
            });
        let z_offset = below(skin).child(offset_now).child(stepper(
            &self.offset_steps,
            &self.offset_stride,
            window,
            cx,
        ));

        let sliders = below(skin)
            .relative()
            .gap(px(4.0))
            .child(follow_the_width(Self::fit_into, cx))
            .children(self.tunings.iter().map(|tuned| tuned.slider.clone()));

        Card::new(DashboardCard::ExtrudeAndTune.title())
            .when(shared.is_none(), |card| {
                card.tool(
                    quiet_note(self.readiness.get().clone(), skin)
                        .debug_selector(|| "readiness to extrude".to_owned()),
                )
            })
            .said_once(shared)
            .when(is_old, |card| card.tool(old_tag(skin)))
            .child(filament)
            .child(z_offset)
            .child(sliders)
    }
}

fn below(skin: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pt(px(12.0))
        .border_t_1()
        .border_color(skin.border)
}
