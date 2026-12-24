use gpui::{Context, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use tiller_client::{Clock, Degrees, FirstDay, Session, SettingsDeed, UnitChoice, Units};

use super::quiet;
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        parts::{card::Card, choice::Choice},
        skin::Skin,
    },
};

pub struct UnitsCard {
    controls: Controls,
    units: Watch<Units>,
    refused: Watch<Option<SharedString>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl UnitsCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            units: Watch::new(connection, Feed::Printer, cx, Session::units),
            refused: why_nothing_is_kept(&controls, cx),
            controls,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn one_of<T: Copy + PartialEq + 'static>(
        &self,
        label: &'static str,
        all: &'static [T],
        name: fn(T) -> &'static str,
        now: T,
        choice: fn(T) -> UnitChoice,
    ) -> impl IntoElement {
        let controls = self.controls.clone();
        let chosen = all.iter().position(|one| *one == now).unwrap_or_default();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(label)
            .child(
                Choice::new(
                    label,
                    label,
                    all.iter().map(|one| name(*one)),
                    chosen,
                    move |index, _, cx| {
                        let measure = SettingsDeed::Measure(choice(all[index])).action();

                        controls.connection.update(cx, |connection, cx| {
                            connection.press(&measure, cx);
                        });
                    },
                )
                .segmented()
                .refused(self.refused.get().clone()),
            )
    }
}

pub fn why_nothing_is_kept<V: 'static>(
    controls: &Controls,
    cx: &mut Context<V>,
) -> Watch<Option<SharedString>> {
    Watch::new(&controls.connection, Feed::Printer, cx, |session| {
        session
            .refuses_new_settings()
            .map(|reason| reason.to_string().into())
    })
}

impl Render for UnitsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let units = *self.units.get();

        Card::new(UnitChoice::TITLE)
            .said_once(self.refused.get().clone())
            .child(quiet(UnitChoice::ABOUT, Skin::of(cx)))
            .child(self.one_of(
                UnitChoice::DEGREES,
                &Degrees::ALL,
                Degrees::label,
                units.degrees,
                UnitChoice::Degrees,
            ))
            .child(self.one_of(
                UnitChoice::CLOCK,
                &Clock::ALL,
                Clock::label,
                units.clock,
                UnitChoice::Clock,
            ))
            .child(self.one_of(
                UnitChoice::WEEK,
                &FirstDay::ALL,
                FirstDay::label,
                units.week,
                UnitChoice::Week,
            ))
    }
}
