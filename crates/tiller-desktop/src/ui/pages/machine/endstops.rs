use gpui::{Context, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Endstops, MachineDeed};

use super::{quiet, with_room_below};
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{button::Look, card::Card},
        skin::Skin,
    },
};

pub struct EndstopsCard {
    asked: Watch<Option<Endstops>>,
    ask: Entity<ActionButton>,
}

impl EndstopsCard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let deed = MachineDeed::AskEndstops.action();

        Self {
            asked: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                Endstops::of(session, seconds_east)
            }),
            ask: cx.new(|cx| ActionButton::new(controls.clone(), deed, Look::Plain, cx)),
        }
    }
}

pub fn endstop_list(asked: &Endstops, skin: Skin) -> impl IntoElement + use<> {
    let spoken = asked
        .rows
        .iter()
        .map(|row| format!("{}: {}", row.name, row.state))
        .collect::<Vec<_>>()
        .join(", ");

    let rows: Vec<_> = asked
        .rows
        .iter()
        .map(|row| {
            let selector = format!("{}: {}", row.name, row.state);
            let state = div()
                .flex_1()
                .min_w_0()
                .when(row.is_triggered, |state| {
                    state
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.accent)
                })
                .child(row.state);

            div()
                .debug_selector(|| selector)
                .flex()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(skin.muted)
                        .child(row.name.clone()),
                )
                .child(state)
        })
        .collect();
    let is_empty = rows.is_empty();

    div()
        .id("endstops")
        .role(Role::Status)
        .aria_label(if is_empty {
            Endstops::NONE.to_owned()
        } else {
            spoken
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .children(rows)
        .when(is_empty, |list| list.child(Endstops::NONE))
        .child(quiet(asked.asked.clone(), skin))
}

impl Render for EndstopsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let list = self
            .asked
            .get()
            .as_ref()
            .map(|asked| endstop_list(asked, skin));

        with_room_below(Some(
            Card::new(Endstops::TITLE)
                .child(quiet(Endstops::INVITATION, skin))
                .children(list)
                .child(div().flex().child(self.ask.clone())),
        ))
    }
}
