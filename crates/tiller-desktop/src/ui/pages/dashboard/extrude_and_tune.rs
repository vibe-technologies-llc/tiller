use gpui::{
    App, Context, Div, Entity, FontWeight, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, DashboardCard, Dial, Readiness, Strides, Tuning};

use super::{old_tag, strides::StepButtons};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        parts::{button::Look, card::Card, choice::Choice, slider::Slider},
        skin::Skin,
    },
};

pub struct ExtrudeAndTuneCard {
    readiness: Watch<SharedString>,
    shared: Watch<Option<SharedString>>,
    is_old: Watch<bool>,
    filament: StepButtons,
    z_offset: Watch<SharedString>,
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
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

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
            filament: StepButtons::new(controls, Strides::of_filament(), cx),
            z_offset: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().printer.shown_z_offset().into()
            }),
            offset_steps: StepButtons::new(controls, Strides::of_the_z_offset(), cx),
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

    fn steps(
        id: &'static str,
        steps: &StepButtons,
        this_one: fn(&mut Self) -> &mut StepButtons,
        cx: &Context<Self>,
    ) -> [Div; 2] {
        let card = cx.entity();
        let choice = Choice::new(
            id,
            steps.strides.label,
            steps.strides.sizes(),
            steps.chosen,
            move |chosen, _, cx: &mut App| {
                card.update(cx, |card, cx| {
                    this_one(card).choose(chosen, cx);
                    cx.notify();
                });
            },
        );
        let half = |button: &Entity<ActionButton>| div().flex_1().min_w_0().child(button.clone());

        [
            div().child(choice),
            div()
                .flex()
                .gap(px(8.0))
                .child(half(&steps.back))
                .child(half(&steps.forth)),
        ]
    }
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let is_old = *self.is_old.get();

        let shared = self.shared.get().clone();
        let filament = section()
            .children(Self::steps(
                "filament",
                &self.filament,
                |card| &mut card.filament,
                cx,
            ))
            .when(shared.is_none(), |filament| {
                filament.child(
                    div()
                        .debug_selector(|| "readiness to extrude".to_owned())
                        .text_color(skin.muted)
                        .child(self.readiness.get().clone()),
                )
            });

        let offset_now = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Z offset"),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(18.0))
                    .when(is_old, |offset| offset.text_color(skin.muted))
                    .child(self.z_offset.get().clone()),
            )
            .child(self.clear.clone())
            .when(*self.can_be_kept.get(), |offset| {
                offset.child(self.keep.clone())
            });
        let z_offset = below(skin).child(offset_now).children(Self::steps(
            "z-offset",
            &self.offset_steps,
            |card| &mut card.offset_steps,
            cx,
        ));

        let sliders = below(skin).children(self.tunings.iter().map(|tuned| tuned.slider.clone()));

        Card::new(DashboardCard::ExtrudeAndTune.title())
            .said_once(shared)
            .when(is_old, |card| card.tool(old_tag(skin)))
            .child(filament)
            .child(z_offset)
            .child(sliders)
    }
}

fn section() -> Div {
    div().flex().flex_col().gap(px(12.0))
}

fn below(skin: Skin) -> Div {
    section()
        .pt(px(16.0))
        .border_t_1()
        .border_color(skin.border)
}
