use gpui::{
    App, Context, Entity, IntoElement, Pixels, Render, Role, SharedString, Window, div, prelude::*,
    px,
};
use tiller_client::{Knob, Output, Session, ShownOutput};

use super::{ONE_LINE_FROM, follow_what_there_is, old_tag};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        fonts::EvenFigures as _,
        parts::{
            card::Card, kept::Kept, room::follow_the_width, slider::Slider, switch::HeldSwitch,
        },
        skin::Skin,
    },
};

pub struct OutputsCard {
    controls: Controls,
    outputs: Watch<Vec<Output>>,
    shared: Watch<Option<SharedString>>,
    is_old: Watch<bool>,
    pub rows: Vec<Kept<OutputRow>>,
}

pub struct OutputRow {
    output: Output,
    shown: Watch<ShownOutput>,
    refused: Watch<Option<SharedString>>,
    shared: Watch<Option<SharedString>>,
    handle: Handle,
    #[cfg(test)]
    pub times_drawn: usize,
}

enum Handle {
    Slider(Entity<Slider>),
    Switch(Entity<HeldSwitch>),
    KlippersOwn,
}

impl OutputsCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            outputs: Watch::new(connection, Feed::Printer, cx, Output::all),
            shared: Watch::new(connection, Feed::Printer, cx, shared_refusal),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            rows: Vec::new(),
            controls,
        }
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_in_one_line = width >= px(ONE_LINE_FROM);

        for row in &self.rows {
            row.view().update(cx, |row, cx| {
                row.stand_in_one_line(is_in_one_line, cx);
            });
        }
    }
}

fn shared_refusal(session: &Session) -> Option<SharedString> {
    Output::shared_refusal(session).map(Into::into)
}

impl OutputRow {
    fn new(controls: &Controls, output: Output, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let (object, asked) = (output.object.clone(), output.clone());

        let shown = Watch::new(
            connection,
            Feed::Object(object.clone()),
            cx,
            move |session| ShownOutput::of(session, &object),
        );
        let refused = Watch::new(connection, Feed::Printer, cx, move |session| {
            asked.refusal(session).map(Into::into)
        });
        let shared = Watch::new(connection, Feed::Printer, cx, shared_refusal);
        let handle = Handle::of(&output, controls, cx);

        cx.observe_self(Self::pass_on).detach();

        let mut row = Self {
            output,
            shown,
            refused,
            shared,
            handle,
            #[cfg(test)]
            times_drawn: 0,
        };

        row.pass_on(cx);
        row
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown.get();
        let refused = self.refused.get().clone();
        let shared = self.shared.get().clone();

        match &self.handle {
            Handle::Slider(slider) => slider.update(cx, |slider, cx| {
                slider.report(shown.value, cx);
                slider.note(shown.turns.clone().map(Into::into), cx);
                slider.refuse(refused, cx);
                slider.say_above(shared, cx);
            }),

            Handle::Switch(switch) => switch.update(cx, |switch, cx| {
                switch.report(shown.is_on(), cx);
                switch.refuse(refused, cx);
            }),

            Handle::KlippersOwn => {}
        }
    }

    fn stand_in_one_line(&mut self, is_in_one_line: bool, cx: &mut Context<Self>) {
        let Handle::Slider(slider) = &self.handle else {
            return;
        };

        if slider.update(cx, |slider, cx| {
            slider.stand_in_one_line(is_in_one_line, cx)
        }) {
            cx.notify();
        }
    }

    fn as_it_is(&self, skin: Skin) -> impl IntoElement {
        let shown = self.shown.get();
        let figures = || div().flex_none().even_figures();

        div()
            .flex()
            .items_center()
            .min_h(px(36.0))
            .gap(px(12.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(self.output.name.clone()),
            )
            .children(shown.turns.clone().map(|turns| {
                figures()
                    .text_size(px(12.0))
                    .text_color(skin.muted)
                    .child(turns)
            }))
            .child(
                figures()
                    .when(shown.is_old, |words| words.text_color(skin.muted))
                    .child(shown.words.clone()),
            )
    }
}

impl Handle {
    fn of(output: &Output, controls: &Controls, cx: &mut Context<OutputRow>) -> Self {
        let connection = controls.connection.clone();
        let (name, pressed) = (output.name.clone(), output.clone());

        match output.knob {
            Knob::Dialled { scale, unit } => {
                let release = move |value, _: &mut Window, cx: &mut App| {
                    connection.update(cx, |connection, cx| {
                        connection.press(&pressed.set_to(value), cx)
                    })
                };

                Self::Slider(cx.new(|cx| Slider::new(name, scale.lowest, scale, unit, release, cx)))
            }

            Knob::Switched => {
                let turn = move |is_on, _: &mut Window, cx: &mut App| {
                    connection.update(cx, |connection, cx| {
                        connection.press(&pressed.turned(is_on), cx)
                    })
                };

                Self::Switch(cx.new(|cx| HeldSwitch::new(name, false, turn, cx)))
            }

            Knob::KlippersOwn => Self::KlippersOwn,
        }
    }
}

impl Render for OutputsCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        follow_what_there_is(
            &mut self.rows,
            &self.outputs.get(),
            |row| &row.output,
            |output, cx| OutputRow::new(&self.controls, output, cx),
            cx,
        );

        let rows = self.rows.iter().map(|row| row.show(window));

        Card::new(Output::title(&self.outputs.get()))
            .said_once(self.shared.get().clone())
            .when(*self.is_old.get(), |card| card.tool(old_tag(Skin::of(cx))))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(follow_the_width(Self::fit_into, cx))
                    .children(rows),
            )
    }
}

impl Render for OutputRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        div()
            .id("output")
            .debug_selector(|| format!("output {}", self.output.name))
            .role(Role::Group)
            .aria_label(format!("{}: {}", self.output.name, self.shown.get().words))
            .w_full()
            .child(match &self.handle {
                Handle::Slider(slider) => slider.clone().into_any_element(),
                Handle::Switch(switch) => switch.clone().into_any_element(),
                Handle::KlippersOwn => self.as_it_is(Skin::of(cx)).into_any_element(),
            })
    }
}
