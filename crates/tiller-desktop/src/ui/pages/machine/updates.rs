mod row;
mod run;

use gpui::{Context, Entity, IntoElement, Render, SharedString, Window, div, prelude::*, px};
use tiller_client::{Session, UpdateRow, UpdatesBlank, UpdatesHead};

use self::{row::Program, run::RunCard};
pub use self::{row::update_line, run::run_shown};
use super::{Buttons, quiet, with_room_below};
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        pages::{dashboard::follow_what_there_is, state_line},
        parts::{
            button::{Button, Look},
            card::Card,
            kept::Kept,
        },
        skin::Skin,
    },
};

pub struct UpdatesCard {
    controls: Controls,
    is_served: Watch<bool>,
    blank: Watch<Option<UpdatesBlank>>,
    head: Watch<Option<UpdatesHead>>,
    refused: Watch<Option<SharedString>>,
    names: Watch<Vec<String>>,
    rows: Vec<Kept<Program>>,
    run: Entity<RunCard>,
    buttons: Buttons<tiller_client::Action>,
}

impl UpdatesCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let run = cx.new(|cx| RunCard::new(connection, cx));

        cx.observe(&run, |_, _, cx| cx.notify()).detach();

        Self {
            is_served: Watch::new(connection, Feed::Printer, cx, Session::serves_updates),
            blank: Watch::new(connection, Feed::Printer, cx, UpdatesBlank::of),
            head: Watch::new(connection, Feed::Printer, cx, UpdatesHead::of),
            refused: Watch::new(connection, Feed::Printer, cx, |session| {
                UpdatesHead::shared_refusal(session).map(Into::into)
            }),
            names: Watch::new(connection, Feed::Printer, cx, |session| {
                UpdateRow::all(session, seconds_east)
                    .into_iter()
                    .map(|row| row.name)
                    .collect()
            }),
            rows: Vec::new(),
            run,
            buttons: Buttons::default(),
            controls,
        }
    }

    #[cfg(test)]
    pub fn rows_drawn(&self, cx: &gpui::App) -> usize {
        self.rows
            .iter()
            .map(|row| row.view().read(cx).times_drawn)
            .sum()
    }

    fn nothing_to_show(&self, blank: &UpdatesBlank, skin: Skin) -> impl IntoElement + use<> {
        let connection = self.controls.connection.clone();
        let try_again = blank.can_try_again.then(|| {
            div().flex().pt(px(8.0)).child(
                Button::new("again", "Try again")
                    .on_press(move |_, cx| connection.read(cx).read_updates_again()),
            )
        });

        div()
            .flex()
            .flex_col()
            .child(blank.title)
            .when(!blank.words.is_empty(), |told| {
                told.child(quiet(blank.words.clone(), skin))
            })
            .children(try_again)
    }
}

impl Render for UpdatesCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = self.names.get().clone();
        let head = self.head.get().clone();
        let deeds = head
            .as_ref()
            .map_or_else(Vec::new, |head| head.deeds.clone());

        follow_what_there_is(
            &mut self.rows,
            &names,
            |row| &row.name,
            |name, cx| Program::new(&self.controls, name, cx),
            cx,
        );
        self.buttons.follow(
            deeds.into_iter().map(|deed| deed.action),
            |action, cx| ActionButton::new(self.controls.clone(), action.clone(), Look::Plain, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let blank = self
            .blank
            .get()
            .as_ref()
            .map(|blank| self.nothing_to_show(blank, skin));
        let told = head.map(|head| {
            div()
                .flex()
                .flex_col()
                .child(state_line(head.headline, head.tone, skin))
                .child(quiet(head.words, skin))
        });
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .children(self.buttons.shown());

        let run = self.run.read(cx).has_a_run().then(|| self.run.clone());
        let is_known = blank.is_none();

        let card = self.is_served.get().then(|| {
            Card::new(UpdatesHead::TITLE)
                .said_once(self.refused.get().clone().filter(|_| is_known))
                .children(run)
                .children(blank)
                .when(is_known, |card| {
                    card.children(told)
                        .child(buttons)
                        .children(self.rows.iter().map(|row| row.show(window)))
                })
        });

        with_room_below(card)
    }
}
