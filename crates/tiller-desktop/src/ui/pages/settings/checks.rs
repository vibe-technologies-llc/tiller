use gpui::{
    App, Context, Div, Entity, IntoElement, Render, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use tiller_client::{Check, CheckRow};

use super::{quiet, units::why_nothing_is_kept};
use crate::{
    connection::{Answer, Connection, Feed, Watch},
    ui::{
        controls::Controls,
        parts::{card::Card, switch::HeldSwitch},
        skin::Skin,
    },
};

pub struct ChecksCard {
    rows: Watch<Vec<CheckRow>>,
    refused: Watch<Option<SharedString>>,
    switches: Vec<(Check, Entity<HeldSwitch>)>,
}

impl ChecksCard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let rows = connection.read(cx).read(CheckRow::all);

        let switches = rows
            .iter()
            .map(|row| {
                let (connection, check) = (connection.clone(), row.check);
                let turn = move |is_on, _: &mut Window, cx: &mut App| {
                    connection.update(cx, |connection, cx| turn(connection, check, is_on, cx))
                };

                (
                    check,
                    cx.new(|cx| HeldSwitch::new(row.title, row.is_on, turn, cx)),
                )
            })
            .collect();

        Self {
            rows: Watch::new(connection, Feed::Printer, cx, CheckRow::all),
            refused: why_nothing_is_kept(controls, cx),
            switches,
        }
    }

    fn pass_on(&self, cx: &mut Context<Self>) {
        let refused = self.refused.get().clone();

        for row in self.rows.get().iter() {
            let switch = self.switches.iter().find(|(check, _)| *check == row.check);

            if let Some((_, switch)) = switch {
                switch.update(cx, |switch, cx| {
                    switch.report(row.is_on, cx);
                    switch.refuse(refused.clone(), cx);
                });
            }
        }
    }
}

fn turn(
    connection: &mut Connection,
    check: Check,
    is_on: bool,
    cx: &mut Context<Connection>,
) -> Option<Answer> {
    let press = connection
        .read(CheckRow::all)
        .into_iter()
        .find(|row| row.check == check && row.is_on != is_on)
        .map(|row| row.press)?;

    connection.press(&press, cx)
}

pub fn check_line(row: &CheckRow, switch: impl IntoElement, skin: Skin) -> Stateful<Div> {
    div()
        .id(row.title)
        .role(Role::ListItem)
        .aria_label(row.title)
        .flex()
        .flex_col()
        .child(switch)
        .child(quiet(row.about, skin))
}

impl Render for ChecksCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.pass_on(cx);

        let skin = Skin::of(cx);
        let rows = self.rows.get();

        let lines: Vec<_> = self
            .switches
            .iter()
            .zip(rows.iter())
            .map(|((_, switch), row)| check_line(row, switch.clone(), skin))
            .collect();

        Card::new(CheckRow::TITLE)
            .said_once(self.refused.get().clone())
            .child(quiet(CheckRow::ABOUT, skin))
            .child(
                div()
                    .id("checks")
                    .role(Role::List)
                    .aria_label(CheckRow::TITLE)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .children(lines),
            )
    }
}
