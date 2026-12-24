use gpui::{Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use tiller_client::{Action, Afterwards, JobCard, MachineBlank, MachineDeed, Section};

use super::{Buttons, with_room_below};
use crate::{
    clock::seconds_east,
    connection::{Connection, Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        pages::{dashboard::what_follows, sections::facts},
        parts::{
            button::{Button, Look},
            card::Card,
            empty::Empty,
            icon::Icon,
        },
        skin::Skin,
    },
};

const TITLE: &str = "This computer";

pub struct ComputerCard {
    controls: Controls,
    blank: Watch<Option<MachineBlank>>,
    section: Watch<Option<Section>>,
    actions: Watch<Vec<Action>>,
    shared: Watch<Option<SharedString>>,
    afterwards: Watch<Option<Afterwards>>,
    buttons: Buttons<Action>,
    call_off: Buttons<Action>,
    #[cfg(test)]
    pub times_drawn: usize,
}

pub struct Versions {
    section: Watch<Section>,
}

fn look_of(action: &Action) -> Look {
    if *action == MachineDeed::ShutDown.action() {
        Look::Danger
    } else {
        Look::Plain
    }
}

impl ComputerCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            blank: Watch::new(connection, Feed::Printer, cx, MachineBlank::of),
            section: Watch::new(connection, Feed::Printer, cx, |session| {
                Section::about_the_computer(session, seconds_east)
            }),
            actions: Watch::new(
                connection,
                Feed::Printer,
                cx,
                MachineDeed::over_the_computer,
            ),
            shared: Watch::new(connection, Feed::Printer, cx, |session| {
                MachineDeed::shared_refusal(session).map(Into::into)
            }),
            afterwards: Watch::new(connection, Feed::Printer, cx, |session| {
                JobCard::of(session, seconds_east)?.afterwards
            }),
            buttons: Buttons::default(),
            call_off: Buttons::default(),
            controls,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn follow_the_buttons(&mut self, cx: &mut Context<Self>) {
        let controls = &self.controls;

        self.buttons.follow(
            self.actions.get().iter().cloned(),
            |action, cx| ActionButton::new(controls.clone(), action.clone(), look_of(action), cx),
            cx,
        );
        self.call_off.follow(
            self.afterwards
                .get()
                .iter()
                .map(|afterwards| afterwards.deed.action.clone()),
            |action, cx| ActionButton::new(controls.clone(), action.clone(), Look::Plain, cx),
            cx,
        );
    }

    fn nothing(&self) -> Option<Empty> {
        self.blank.get().as_ref().map(|blank| {
            let connection = self.controls.connection.clone();
            let again = blank.can_try_again.then(|| {
                Button::new("read-again", "Try again")
                    .on_press(move |_, cx| connection.read(cx).read_computer_again())
            });

            Empty::new(Icon::Machine, blank.title, blank.words.clone())
                .in_a_card()
                .children(again)
        })
    }
}

impl Render for ComputerCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        self.follow_the_buttons(cx);

        let skin = Skin::of(cx);
        let told = self
            .section
            .get()
            .as_ref()
            .map(|section| facts(section, skin));
        let afterwards = self.afterwards.get();
        let waiting = afterwards
            .iter()
            .zip(self.call_off.shown())
            .map(|(afterwards, call_off)| what_follows(afterwards, call_off));

        let refused = self.shared.get().clone().map(|reason| {
            div()
                .debug_selector(|| format!("said once in {TITLE}"))
                .text_size(px(13.0))
                .text_color(skin.warning)
                .child(reason)
        });

        with_room_below(Some(
            Card::new(TITLE)
                .children(self.nothing())
                .children(told)
                .children(waiting)
                .children(refused)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .children(self.buttons.shown()),
                ),
        ))
    }
}

impl Versions {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        Self {
            section: Watch::new(connection, Feed::Printer, cx, Section::about_the_versions),
        }
    }
}

impl Render for Versions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.section.get();

        with_room_below(Some(
            Card::new(section.title).child(facts(&section, Skin::of(cx))),
        ))
    }
}
