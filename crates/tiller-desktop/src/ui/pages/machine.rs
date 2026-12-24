use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{Page, SetupHead, Topic};

use super::state_line;
use crate::{
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            card::Card,
            empty::Empty,
        },
        skin::Skin,
    },
};

const GAP: f32 = 20.0;

pub struct Machine {
    desk: Entity<Desk>,
    is_offered: Watch<bool>,
    head: Watch<Option<SetupHead>>,
}

impl Machine {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_setup();

        Self {
            desk: desk.clone(),
            is_offered: Watch::new(connection, Feed::Printer, cx, SetupHead::is_offered),
            head: Watch::new(connection, Feed::Topic(Topic::Setup), cx, SetupHead::of),
        }
    }

    fn setting_up(&self, skin: Skin) -> Card {
        let desk = self.desk.clone();
        let state = self
            .head
            .get()
            .as_ref()
            .map(|head| state_line(head.headline, head.tone, skin));

        Card::new(SetupHead::TITLE)
            .child(SetupHead::ABOUT)
            .children(state)
            .child(
                div().flex().child(
                    Button::new("set-up", SetupHead::OPEN)
                        .look(Look::Primary)
                        .on_press(move |_, cx| desk.update(cx, Desk::open_the_setup)),
                ),
            )
    }
}

impl Render for Machine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = self.is_offered.get().then(|| self.setting_up(Skin::of(cx)));

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(card)
            .child(Empty::new(
                Page::Machine.into(),
                Page::NOT_BUILT_YET,
                Page::Machine.will_hold(),
            ))
    }
}
