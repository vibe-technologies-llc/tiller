use gpui::{Context, Entity, IntoElement, Render, SharedString, Task, Window, div, prelude::*, px};
use tiller_client::{Session, SetupHint, Topic};

use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            card::Card,
        },
    },
};

pub struct SetupHintCard {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    hint: Watch<Option<SetupHint>>,
    refused: Watch<Option<SharedString>>,
    waiting: Option<Task<()>>,
}

impl SetupHintCard {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_setup();

        Self {
            hint: Watch::new(connection, Feed::Topic(Topic::Setup), cx, SetupHint::of),
            refused: Watch::new(connection, Feed::Printer, cx, refusal),
            connection: connection.clone(),
            desk: desk.clone(),
            waiting: None,
        }
    }

    pub fn has_something_to_say(&self) -> bool {
        self.hint.get().is_some()
    }

    fn put_aside(&mut self, cx: &mut Context<Self>) {
        if self.waiting.is_some() {
            return;
        }

        let answer = self.connection.update(cx, Connection::put_the_setup_aside);

        self.waiting = answer.map(|answer| {
            cx.spawn(async move |this, cx| {
                let _any_answer_ends_the_wait = answer.recv().await;

                let _the_card_may_be_gone = this.update(cx, |card, cx| {
                    card.waiting = None;
                    cx.notify();
                });
            })
        });
        cx.notify();
    }
}

fn refusal(session: &Session) -> Option<SharedString> {
    session
        .refuses_to_put_the_setup_aside()
        .map(|reason| reason.to_string().into())
}

impl Render for SetupHintCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let desk = self.desk.clone();
        let card = cx.entity();

        let look = Button::new("look", SetupHint::LOOK)
            .look(Look::Primary)
            .on_press(move |_, cx| desk.update(cx, Desk::open_the_setup));
        let aside = Button::new("aside", SetupHint::PUT_ASIDE)
            .look(Look::Bare)
            .refused(self.refused.get().clone())
            .busy(self.waiting.is_some())
            .on_press(move |_, cx| card.update(cx, Self::put_aside));

        div().children(self.hint.get().as_ref().map(|hint| {
            Card::new(hint.title).child(hint.words.clone()).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(look)
                    .child(aside),
            )
        }))
    }
}
