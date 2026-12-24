mod code;
mod form;

use gpui::{
    App, Context, Div, Entity, IntoElement, Render, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use tiller_client::{ReceiverDeed, ReceiverForm, ReceiverRow, ShownReceivers, ShownTest};

use super::quiet;
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
            switch::HeldSwitch,
        },
        skin::Skin,
    },
};

pub struct NoticesCard {
    controls: Controls,
    shown: Watch<Option<ShownReceivers>>,
    switches: Vec<((String, String), Entity<HeldSwitch>)>,
}

impl NoticesCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        cx.on_release(|card, cx| card.controls.connection.read(cx).forget_the_code())
            .detach();

        Self {
            shown: Watch::new(&controls.connection, Feed::Printer, cx, ShownReceivers::of),
            switches: Vec::new(),
            controls,
        }
    }

    fn switch(&mut self, row: &ReceiverRow, cx: &mut Context<Self>) -> Entity<HeldSwitch> {
        let key = (row.id.clone(), row.name.clone());
        let known = self.switches.iter().find(|(known, _)| *known == key);

        let switch = if let Some((_, switch)) = known {
            switch.clone()
        } else {
            let switch = self.new_switch(row, cx);

            self.switches.retain(|((id, _), _)| *id != row.id);
            self.switches.push((key, switch.clone()));
            switch
        };

        switch.update(cx, |switch, cx| {
            switch.report(row.is_on, cx);
            switch.refuse(row.switch_refused.clone().map(Into::into), cx);
        });

        switch
    }

    fn new_switch(&self, row: &ReceiverRow, cx: &mut Context<Self>) -> Entity<HeldSwitch> {
        let connection = self.controls.connection.clone();
        let (id, is_on) = (row.id.clone(), row.is_on);
        let label = format!("Tell {}", row.name);

        cx.new(|cx| {
            HeldSwitch::new(
                label,
                is_on,
                move |is_on, _, cx| {
                    let deed = ReceiverDeed::Switch {
                        id: id.clone(),
                        is_on,
                    };

                    connection.update(cx, |connection, cx| connection.press(&deed.into(), cx))
                },
                cx,
            )
        })
    }

    fn line(&mut self, row: &ReceiverRow, skin: Skin, cx: &mut Context<Self>) -> Stateful<Div> {
        let (testing, changing, removing) = (
            self.controls.clone(),
            self.controls.clone(),
            self.controls.clone(),
        );
        let (test, removal) = (row.test.clone(), row.removal.clone());
        let receiver = row.receiver.clone();
        let switch = self.switch(row, cx);

        receiver_line(
            row,
            switch,
            move |window, cx| testing.press(&test, |_, _| {}, window, cx),
            move |window, cx| {
                let form = changing
                    .connection
                    .read(cx)
                    .read(|session| ReceiverForm::of(session, &receiver));

                form::open(&changing, form, window, cx);
            },
            move |window, cx| removing.press(&removal, |_, _| {}, window, cx),
            skin,
        )
    }

    fn buttons(&self, shown: &ShownReceivers) -> Div {
        let refused: Option<SharedString> = shown.refused.clone().map(Into::into);
        let (setting_up, adding) = (self.controls.clone(), self.controls.clone());
        let action = shown.set_up.clone();

        let set_up = shown.nothing.is_some().then(|| {
            Button::new("set-up", ShownReceivers::SET_UP)
                .look(Look::Primary)
                .icon(Icon::Plus)
                .refused(refused.clone())
                .on_press(move |window, cx| {
                    let answer = setting_up
                        .connection
                        .update(cx, |connection, cx| connection.press(&action, cx));

                    if let Some(answer) = answer {
                        code::open_once_answered(&setting_up, answer, window, cx);
                    }
                })
        });
        let another = Button::new("another", ShownReceivers::ANOTHER)
            .refused(refused)
            .on_press(move |window, cx| {
                let form = adding.connection.read(cx).read(ReceiverForm::new);

                form::open(&adding, form, window, cx);
            });

        div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .children(set_up)
            .child(another)
    }

    fn try_again(&self) -> Div {
        let connection = self.controls.connection.clone();
        let again = Button::new("again", ShownReceivers::TRY_AGAIN).on_press(
            move |_: &mut Window, cx: &mut App| {
                connection.read(cx).read_receivers_again();
            },
        );

        div().flex().child(again)
    }
}

pub fn receiver_line(
    row: &ReceiverRow,
    switch: impl IntoElement,
    on_test: impl Fn(&mut Window, &mut App) + 'static,
    on_change: impl Fn(&mut Window, &mut App) + 'static,
    on_remove: impl Fn(&mut Window, &mut App) + 'static,
    skin: Skin,
) -> Stateful<Div> {
    let is_testing = row.tested.as_ref().is_some_and(|test| test.is_under_way);

    let test = Button::new("test", ReceiverRow::TEST)
        .spoken(Some(format!("Send a test to {}", row.name).into()))
        .refused(row.test_refused.clone())
        .busy(is_testing)
        .on_press(on_test);
    let change = Button::icon_only(
        "change",
        format!("{} {}", ReceiverRow::CHANGE, row.name),
        Icon::Pencil,
    )
    .on_press(on_change);
    let remove = Button::icon_only(
        "remove",
        format!("{} {}", ReceiverRow::REMOVE, row.name),
        Icon::Bin,
    )
    .on_press(on_remove);

    let kind = format!("{}, {}", row.service, row.leads_to);
    let spoken = format!("{}: {kind}, {}", row.name, row.words);

    div()
        .id(SharedString::from(row.id.clone()))
        .role(Role::Group)
        .aria_label(spoken)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(200.0))
                        .child(row.name.clone())
                        .child(quiet(kind, skin))
                        .child(quiet(row.words.clone(), skin)),
                )
                .child(test)
                .child(change)
                .child(remove),
        )
        .child(switch)
        .children(row.tested.as_ref().map(|test| tested(test, skin)))
}

fn tested(test: &ShownTest, skin: Skin) -> Stateful<Div> {
    let colour = if test.is_trouble {
        skin.warning
    } else {
        skin.muted
    };
    let name = test.words.clone();

    div()
        .id("tested")
        .debug_selector(|| name)
        .role(Role::Status)
        .aria_label(test.words.clone())
        .text_size(px(13.0))
        .text_color(colour)
        .child(test.words.clone())
}

impl Render for NoticesCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let Some(shown) = self.shown.get().clone() else {
            return div();
        };

        let lines: Vec<_> = shown
            .rows
            .iter()
            .map(|row| self.line(row, skin, cx))
            .collect();

        let problem = shown.problem.clone().map(|problem| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().text_color(skin.warning).child(problem))
                .child(self.try_again())
        });

        div().child(
            Card::new(ShownReceivers::TITLE)
                .child(quiet(ShownReceivers::ABOUT, skin))
                .children(problem)
                .children(shown.nothing)
                .when(!lines.is_empty(), |card| {
                    card.child(div().flex().flex_col().gap(px(20.0)).children(lines))
                })
                .child(self.buttons(&shown)),
        )
    }
}
