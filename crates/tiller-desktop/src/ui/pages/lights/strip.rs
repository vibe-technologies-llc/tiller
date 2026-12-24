use gpui::{App, Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Action, LightsDeed, LightsSubject, ShownLights, StripCard, Tint};

use super::{StripDrawing, opens, quiet};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            choice::Choice,
            labelled::{Labelled, named_above},
            switch::HeldSwitch,
            text_field::{Lettering, TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const EXAMPLE: &str = "#ff8800";

pub struct StripRow {
    pub strip: String,
    controls: Controls,
    card: Watch<Option<StripCard>>,
    switch: Entity<HeldSwitch>,
    drawing: Entity<StripDrawing>,
    follow: Entity<ActionButton>,
    forget: Entity<ActionButton>,
    typed: Entity<TextField>,
    problem: Option<&'static str>,
    target: usize,
    is_open: bool,
}

impl StripRow {
    pub fn new(
        controls: &Controls,
        strip: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;
        let looked_for = strip.clone();
        let row = cx.weak_entity();
        let turn = move |is_on, _: &mut Window, cx: &mut App| {
            let (connection, action) = row
                .read_with(cx, |row, _| {
                    let action = row.card.get().as_ref()?.turned(is_on);

                    Some((row.controls.connection.clone(), action))
                })
                .ok()??;

            connection.update(cx, |connection, cx| connection.press(&action, cx))
        };
        let button = |deed: LightsDeed, look, cx: &mut Context<Self>| {
            let controls = controls.clone();

            cx.new(|cx| ActionButton::new(controls, deed.into(), look, cx))
        };
        let typed = cx.new(|cx| {
            TextField::new(StripCard::TYPED, EXAMPLE, window, cx).lettering(Lettering::Code)
        });

        cx.subscribe_in(&typed, window, |row, _, event, window, cx| match event {
            TextFieldEvent::Changed => {
                row.problem = None;
                cx.notify();
            }

            TextFieldEvent::Submitted => row.show_the_typed(window, cx),
            TextFieldEvent::Left => {}
        })
        .detach();
        cx.observe_self(Self::pass_on).detach();

        let mut row = Self {
            card: Watch::new(connection, Feed::Lights, cx, move |session| {
                ShownLights::of(session)?
                    .strips
                    .into_iter()
                    .find(|card| card.strip == looked_for)
            }),
            switch: cx.new(|cx| HeldSwitch::new(StripCard::SWITCH, false, turn, cx)),
            drawing: cx.new(|_| StripDrawing::new(None)),
            follow: button(
                LightsDeed::FollowThePrint {
                    strip: strip.clone(),
                    part: None,
                },
                Look::Primary,
                cx,
            ),
            forget: button(
                LightsDeed::Forget {
                    strip: strip.clone(),
                },
                Look::Bare,
                cx,
            ),
            typed,
            problem: None,
            target: 0,
            is_open: false,
            controls: controls.clone(),
            strip,
        };

        cx.observe(&row.switch, |_, _, cx| cx.notify()).detach();
        cx.observe(&row.drawing, |_, _, cx| cx.notify()).detach();
        row.pass_on(cx);
        row
    }

    #[cfg(test)]
    pub fn times_drawn(&self, cx: &App) -> usize {
        self.drawing.read(cx).times_drawn
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.card.get().clone() else {
            return;
        };

        self.target = self.target.min(card.targets.len().saturating_sub(1));
        self.switch.update(cx, |switch, cx| {
            switch.report(card.is_used, cx);
            switch.refuse(card.turn_refused.map(Into::into), cx);
        });
        self.drawing
            .update(cx, |drawing, cx| drawing.show(card.picture.as_ref(), cx));
    }

    fn press(&self, action: &Action, window: &mut Window, cx: &mut Context<Self>) {
        let (controls, action) = (self.controls.clone(), action.clone());

        window.defer(cx, move |window, cx| {
            controls.press(&action, |_, _| {}, window, cx);
        });
    }

    fn show_the_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.typed.read(cx).text().to_owned();
        let read = self
            .card
            .get()
            .as_ref()
            .map(|card| card.typed(self.target, &text));

        match read {
            Some(Ok(action)) => self.press(&action, window, cx),

            Some(Err(problem)) => {
                self.problem = Some(problem);
                cx.notify();
            }

            None => {}
        }
    }

    fn colours(
        &self,
        card: &StripCard,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let shows = |id: &str, label: &str, action: Action| {
            Button::new(id.to_owned(), label.to_owned())
                .refused(card.press_refused.clone())
                .on_press(presses(cx, move |row, window, cx| {
                    row.press(&action, window, cx);
                }))
        };

        let row = cx.weak_entity();
        let targets = card.targets.iter().map(|target| target.label.clone());
        let which = (card.targets.len() > 1).then(|| {
            let choice = Choice::new(
                "where",
                StripCard::WHERE,
                targets,
                self.target,
                move |at, _, cx| {
                    let _the_row_may_be_gone = row.update(cx, |row, cx| {
                        row.target = at;
                        cx.notify();
                    });
                },
            )
            .in_a_grid();

            named_above(StripCard::WHERE, choice, skin)
        });

        let tints = Tint::ALL.map(|tint| {
            shows(tint.label(), tint.label(), card.tinted(self.target, tint)).glowing(tint.glow())
        });
        let dark = shows("dark", StripCard::DARK, card.darkened(self.target));

        let show_typed = Button::new("show typed", StripCard::SHOW_TYPED)
            .refused(card.press_refused.clone())
            .on_press(presses(cx, Self::show_the_typed));

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(which)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .children(tints)
                    .child(dark),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap(px(8.0))
                    .child(
                        div().w(px(240.0)).child(
                            Labelled::new(StripCard::TYPED, &self.typed).problem(self.problem),
                        ),
                    )
                    .child(show_typed),
            )
    }
}

impl Render for StripRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        let Some(card) = self.card.get().clone() else {
            return div();
        };
        let (row, is_open) = (cx.weak_entity(), self.is_open);

        let colour = Button::new("colour", StripCard::COLOUR)
            .expanded(is_open)
            .refused(card.press_refused.clone())
            .on_press(move |_, cx| {
                let _the_row_may_be_gone = row.update(cx, |row, cx| {
                    row.is_open = !row.is_open;
                    cx.notify();
                });
            });
        let set_up = Button::new("set up", StripCard::SET_UP)
            .spoken(Some(format!("{} {}", StripCard::SET_UP, card.name).into()))
            .on_press(opens(
                &self.controls.connection,
                LightsSubject::Strip(self.strip.clone()),
            ));

        let troubles = card
            .troubles
            .iter()
            .map(|trouble| div().text_color(skin.warning).child(trouble.clone()));
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .when(card.follow.is_some(), |buttons| {
                buttons.child(self.follow.clone())
            })
            .child(colour)
            .child(set_up)
            .when(card.forget.is_some(), |buttons| {
                buttons.child(self.forget.clone())
            });

        let inside = Card::new(card.name.clone())
            .child(self.switch.clone())
            .child(quiet(card.about.clone(), skin))
            .when(card.picture.is_some(), |inside| {
                inside.child(self.drawing.clone())
            })
            .child(div().child(card.says.clone()))
            .children(troubles)
            .child(buttons)
            .when(is_open, |inside| {
                inside.child(self.colours(&card, skin, cx))
            });

        div().child(
            div()
                .id("strip card")
                .role(Role::Group)
                .aria_label(card.name)
                .w_full()
                .child(inside),
        )
    }
}

fn presses<V: 'static, Press>(
    cx: &Context<V>,
    press: Press,
) -> impl Fn(&mut Window, &mut App) + 'static + use<V, Press>
where
    Press: Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
{
    let view = cx.weak_entity();

    move |window, cx| {
        let _the_view_may_be_gone = view.update(cx, |view, cx| press(view, window, cx));
    }
}
