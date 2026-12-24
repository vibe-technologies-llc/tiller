use gpui::{Context, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Action, QueueHead, QueueWork};

use super::{News, news};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Connection, Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{button::Look, facts::facts},
        skin::Skin,
    },
};

const WIDEST_WORDS: f32 = 620.0;
const WIDEST_FACTS: f32 = 660.0;
const FACTS_IN_ONE_LINE_FROM: f32 = 700.0;

pub struct Head {
    connection: Entity<Connection>,
    shown: Option<QueueHead>,
    next: Entity<ActionButton>,
    clearing: Entity<ActionButton>,
    _news: Watch<News>,
}

impl Head {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let button = |look, cx: &mut Context<Self>| {
            let action = Action::Queue(QueueWork::Pause);

            cx.new(|cx| ActionButton::new(controls.clone(), action, look, cx))
        };

        cx.observe_self(Self::look_again).detach();

        let mut head = Self {
            shown: None,
            next: button(Look::Plain, cx),
            clearing: button(Look::Bare, cx),
            _news: Watch::new(&controls.connection, Feed::Printer, cx, news),
            connection: controls.connection.clone(),
        };

        head.look_again(cx);
        head
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        self.shown = self
            .connection
            .read(cx)
            .read(|session| QueueHead::of(session, since_the_epoch(), seconds_east));

        let Some(QueueHead { deed, clearing, .. }) = self.shown.clone() else {
            return;
        };
        let look = match deed.action {
            Action::Queue(QueueWork::Start) => Look::Primary,
            _ => Look::Plain,
        };

        self.next.update(cx, |next, cx| {
            next.turn_into(deed.action, &deed.label, cx);
            next.dress(look, cx);
        });
        self.clearing.update(cx, |button, cx| {
            button.turn_into(clearing.action, &clearing.label, cx);
        });
    }
}

impl Render for Head {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let columns = if window.viewport_size().width < px(FACTS_IN_ONE_LINE_FROM) {
            2
        } else {
            4
        };

        let Some(head) = &self.shown else {
            return div();
        };

        let spoken = [Some(head.headline.as_str()), head.why.as_deref()]
            .into_iter()
            .flatten()
            .chain([head.words.as_str()])
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(". ");
        let headline = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                div()
                    .flex_none()
                    .size(px(8.0))
                    .rounded_full()
                    .bg(skin.tone(head.tone)),
            )
            .child(div().min_w_0().child(head.headline.clone()));

        let says = div()
            .id("state of the queue")
            .debug_selector(|| "state of the queue".to_owned())
            .role(Role::Status)
            .aria_label(spoken)
            .flex()
            .flex_col()
            .gap(px(4.0))
            .max_w(px(WIDEST_WORDS))
            .child(headline)
            .children(head.why.clone())
            .when(!head.words.is_empty(), |says| {
                says.child(head.words.clone())
            });

        div().child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .p(px(16.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.panel)
                .child(says)
                .child(div().max_w(px(WIDEST_FACTS)).child(facts(
                    "About the queue",
                    &head.facts,
                    columns,
                    skin.text,
                    skin,
                )))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(self.next.clone())
                        .child(self.clearing.clone()),
                ),
        )
    }
}
