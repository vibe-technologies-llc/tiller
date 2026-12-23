mod assistant_card;
mod clients;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};

use self::assistant_card::AssistantCard;
use crate::{assistant::Assistant, desk::Desk};

const WIDEST: f32 = 760.0;

pub struct Settings {
    assistant: Entity<AssistantCard>,
}

impl Settings {
    pub fn new(desk: &Entity<Desk>, assistant: &Entity<Assistant>, cx: &mut Context<Self>) -> Self {
        Self {
            assistant: cx.new(|cx| AssistantCard::new(desk.clone(), assistant.clone(), cx)),
        }
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(WIDEST))
            .child(self.assistant.clone())
    }
}
