use gpui::{
    App, Context, IntoElement, Render, Role, SharedString, Task, Window, div, prelude::*, px,
};
use tiller_client::{MachineDeed, PowerRow, Session};

use super::{Buttons, quiet, with_a_short_name, with_room_below};
use crate::{
    connection::{Answer, Feed, Watch},
    ui::{
        controls::Controls,
        pages::{dashboard::follow_what_there_is, state_line},
        parts::{card::Card, kept::Kept, switch::Switch},
        skin::Skin,
    },
};

pub struct PowerCard {
    controls: Controls,
    names: Watch<Vec<String>>,
    rows: Vec<Kept<Device>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

pub struct Device {
    controls: Controls,
    name: String,
    row: Watch<Option<PowerRow>>,
    refused: Watch<Option<SharedString>>,
    either_way: Buttons<MachineDeed>,
    waiting: Option<Task<()>>,
}

fn device_called(session: &Session, name: &str) -> Option<PowerRow> {
    PowerRow::all(session)?
        .into_iter()
        .find(|row| row.name == name)
}

impl PowerCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        Self {
            names: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                PowerRow::all(session)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|row| row.name)
                    .collect()
            }),
            rows: Vec::new(),
            controls,
            #[cfg(test)]
            times_drawn: 0,
        }
    }
}

impl Device {
    fn new(controls: &Controls, name: String, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let (wanted, asked) = (name.clone(), name.clone());

        Self {
            row: Watch::new(connection, Feed::Printer, cx, move |session| {
                device_called(session, &wanted)
            }),
            refused: Watch::new(connection, Feed::Printer, cx, move |session| {
                let next = device_called(session, &asked)?.next()?.action();

                session
                    .offer(&next)
                    .reason()
                    .map(|reason| reason.to_string().into())
            }),
            controls: controls.clone(),
            name,
            either_way: Buttons::default(),
            waiting: None,
        }
    }

    fn turn(&self, is_on: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(deed) = self.row.get().as_ref().map(|row| row.switching(is_on)) else {
            return;
        };

        if self.waiting.is_some() {
            return;
        }

        let device = cx.weak_entity();
        let controls = self.controls.clone();
        let on_sent = move |answer: Answer, cx: &mut App| {
            let _the_page_may_be_gone = device.update(cx, |device, cx| device.wait_for(answer, cx));
        };

        window.defer(cx, move |window, cx| {
            controls.press(&deed.action(), on_sent, window, cx);
        });
    }

    fn wait_for(&mut self, answer: Answer, cx: &mut Context<Self>) {
        self.waiting = Some(cx.spawn(async move |this, cx| {
            let _any_answer_ends_the_wait = answer.recv().await;

            let _the_page_may_be_gone = this.update(cx, |device, cx| {
                device.waiting = None;
                cx.notify();
            });
        }));

        cx.notify();
    }
}

pub fn power_line(
    row: &PowerRow,
    is_busy: bool,
    refused: Option<SharedString>,
    on_turn: impl Fn(bool, &mut Window, &mut App) + 'static,
    skin: Skin,
) -> gpui::Stateful<gpui::Div> {
    let about = if is_busy {
        PowerRow::SWITCHING.to_owned()
    } else {
        row.about.clone()
    };
    let spoken = [
        format!("{}: {}", row.name, row.state),
        about.clone(),
        row.trouble.unwrap_or_default().to_owned(),
        row.afterwards.clone().unwrap_or_default(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(". ");
    let selector = format!("{}: {}", row.name, row.state);

    let head = match row.is_on {
        Some(is_on) => Switch::new("switch", row.name.clone(), is_on, on_turn)
            .refused(refused)
            .into_any_element(),

        None => div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .min_h(px(36.0))
            .child(div().flex_1().min_w_0().child(row.name.clone()))
            .child(state_line(row.state, row.tone, skin))
            .into_any_element(),
    };

    div()
        .id(SharedString::from(row.name.clone()))
        .debug_selector(|| selector)
        .role(Role::Group)
        .aria_label(spoken)
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(head)
        .child(quiet(about, skin))
        .children(row.trouble.map(|trouble| quiet(trouble, skin)))
        .children(
            row.afterwards
                .clone()
                .map(|afterwards| div().text_size(px(13.0)).child(afterwards)),
        )
}

impl Render for PowerCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        follow_what_there_is(
            &mut self.rows,
            &self.names.get(),
            |row| &row.name,
            |name, cx| Device::new(&self.controls, name, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let rows = self.rows.iter().enumerate().map(|(index, row)| {
            div()
                .w_full()
                .when(index > 0, |line| {
                    line.pt(px(12.0)).border_t_1().border_color(skin.border)
                })
                .child(row.show(window))
        });
        let has_any = !self.rows.is_empty();

        with_room_below(has_any.then(|| Card::new(PowerRow::TITLE).children(rows)))
    }
}

impl Render for Device {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = self.row.get().clone();
        let either_way = row
            .iter()
            .filter(|row| row.is_on.is_none())
            .flat_map(|row| [true, false].map(|is_on| row.switching(is_on)));

        self.either_way.follow(
            either_way,
            |deed, cx| with_a_short_name(&self.controls, deed, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let device = cx.entity();
        let knows_which = row.as_ref().is_some_and(|row| row.is_on.is_some());

        let line = row.map(|row| {
            power_line(
                &row,
                self.waiting.is_some(),
                self.refused.get().clone(),
                move |is_on, window, cx| {
                    device.update(cx, |device, cx| device.turn(is_on, window, cx));
                },
                skin,
            )
            .when(!knows_which, |line| {
                line.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .children(self.either_way.shown()),
                )
            })
        });

        div().w_full().children(line)
    }
}
