use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::TidingKind;

use super::{a_row, quiet};
use crate::{
    desk::Desk,
    preferences::Background,
    ui::{
        parts::{card::Card, switch::Switch},
        skin::Skin,
    },
};

const TITLE: &str = "On this computer";
const STAY: &str = "Stay in the tray";
const HOW_IT_STAYS: &str = "Closing the window leaves tiller in the tray, where it follows your printers and tells you \
     about their prints. Quit in the tray's menu ends it.";
const NO_TRAY: &str = "This desktop shows no tray, so closing the window ends tiller";
const TELL: &str = "Tell about prints";
const HOW_IT_TELLS: &str = "As a notification of this computer, for every printer in your list. Nothing leaves the \
     computer. What you do in this window yourself is not told.";
const NOTHING_IS_TOLD: &str = "Only with “Tell about prints”";

pub struct BackgroundCard {
    desk: Entity<Desk>,
}

impl BackgroundCard {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();

        Self { desk }
    }

    fn switch(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        is_on: bool,
        change: impl Fn(&mut Background, bool) + 'static,
    ) -> Switch {
        let desk = self.desk.clone();

        Switch::new(id, label, is_on, move |is_on, _, cx| {
            desk.update(cx, |desk, cx| {
                desk.change_the_background(|background| change(background, is_on), cx);
            });
        })
        .named_beside()
    }
}

impl Render for BackgroundCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let desk = self.desk.read(cx);
        let background = desk.background().clone();
        let has_a_tray = desk.has_a_tray();

        let has_none = background.stays_in_the_tray && !has_a_tray;

        let stay = (!cfg!(target_os = "macos")).then(|| {
            let switch = self.switch(
                "stay",
                STAY,
                background.stays_in_the_tray,
                |background, is_on| background.stays_in_the_tray = is_on,
            );

            a_row(STAY, HOW_IT_STAYS, switch, skin)
        });
        let tell = self.switch("tell", TELL, background.tells, |background, is_on| {
            background.tells = is_on;
        });
        let kinds = TidingKind::ALL
            .into_iter()
            .enumerate()
            .map(|(index, kind)| {
                let switch = self
                    .switch(
                        ("tell-kind", index),
                        kind.label(),
                        background.is_told(kind),
                        move |background, is_on| background.tell(kind, is_on),
                    )
                    .refused((!background.tells).then_some(NOTHING_IS_TOLD));

                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .pl(px(16.0))
                    .child(div().flex_1().min_w_0().child(kind.label()))
                    .child(div().flex_none().child(switch))
            });

        Card::new(TITLE)
            .children(stay)
            .children(
                (has_none && !cfg!(target_os = "macos"))
                    .then(|| quiet(format!("{NO_TRAY}."), skin)),
            )
            .child(a_row(TELL, HOW_IT_TELLS, tell, skin))
            .children(kinds.collect::<Vec<_>>())
    }
}
