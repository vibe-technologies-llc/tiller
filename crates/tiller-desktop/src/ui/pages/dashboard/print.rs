use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render, Role, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, Afterwards, Blank, DashboardCard, JobCard};

use super::{leave_out::LeaveOut, old_tag};
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        pages::viewer::ViewerDesk,
        parts::{
            button::Look,
            card::Card,
            facts::facts,
            icon::{Glyph, Icon},
            picture::Picture,
            room::follow_the_width,
            tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const PICTURE_SIDE: u32 = 200;
const DENSEST_SCREEN: u32 = 2;
const HERO_PICTURE: f32 = 196.0;
const STACKED_PICTURE: f32 = 112.0;
const A_STRIP_FROM: f32 = 800.0;
const FACTS_IN_A_COLUMN: u16 = 3;
const IDLE_PICTURE: f32 = 112.0;
const DEED: f32 = 128.0;
const LONGEST_MESSAGE: f32 = 160.0;

pub struct PrintCard {
    card: Watch<Option<JobCard>>,
    blank: Watch<Blank>,
    pub picture: Entity<Picture>,
    next: Entity<ActionButton>,
    cancel: Entity<ActionButton>,
    call_off: Entity<ActionButton>,
    leave_out: Entity<LeaveOut>,
    viewer: ViewerDesk,
    is_a_strip: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl PrintCard {
    pub fn new(controls: &Controls, viewer: ViewerDesk, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let picture = cx.new(|cx| {
            Picture::new(
                connection.clone(),
                |session| {
                    session
                        .known()
                        .printer
                        .picture(PICTURE_SIDE * DENSEST_SCREEN)
                },
                cx,
            )
            .bare()
        });
        let button = |action, look, cx: &mut Context<Self>| {
            cx.new(|cx| ActionButton::new(controls.clone(), action, look, cx).filling())
        };

        let leave_out = cx.new(|cx| LeaveOut::new(controls.clone(), cx));

        cx.observe_self(Self::offer_what_comes_next).detach();
        cx.observe(&leave_out, |_, _, cx| cx.notify()).detach();

        let mut print = Self {
            card: Watch::new(connection, Feed::Printer, cx, |session| {
                JobCard::of(session, seconds_east)
            }),
            blank: Watch::new(connection, Feed::Printer, cx, Blank::without_a_print),
            picture,
            next: button(Action::Pause, Look::Primary, cx),
            cancel: button(Action::Cancel, Look::Danger, cx),
            call_off: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::CallOffPower, Look::Plain, cx)
            }),
            leave_out,
            viewer,
            is_a_strip: false,
            #[cfg(test)]
            times_drawn: 0,
        };

        print.offer_what_comes_next(cx);
        print
    }

    fn offer_what_comes_next(&mut self, cx: &mut Context<Self>) {
        let Some(deed) = self.card.get().as_ref().map(|card| card.deed.clone()) else {
            return;
        };

        self.next.update(cx, |next, cx| {
            next.turn_into(deed.action, &deed.label, cx);
        });
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_a_strip = width >= px(A_STRIP_FROM);

        if self.is_a_strip != is_a_strip {
            self.is_a_strip = is_a_strip;
            cx.notify();
        }
    }

    fn picture(&self, side: f32) -> Div {
        div().flex_none().size(px(side)).child(self.picture.clone())
    }

    fn about(&self, card: &JobCard, skin: Skin) -> Div {
        let (size, height) = if self.is_a_strip {
            (34.0, 42.0)
        } else {
            (24.0, 31.0)
        };

        let name = div()
            .id("print-name")
            .debug_selector(|| "print-name".to_owned())
            .text_size(px(size))
            .line_height(px(height))
            .font_weight(FontWeight::BOLD)
            .line_clamp(2)
            .text_ellipsis()
            .tooltip(Tooltip::build(card.name.clone(), None))
            .when(card.is_old, |name| name.text_color(skin.muted))
            .child(card.name.clone());
        let state = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_color(skin.muted)
            .child(div().size(px(8.0)).rounded_full().bg(skin.tone(card.tone)))
            .child(card.headline)
            .when(card.is_old, |state| {
                state.child(div().pl(px(6.0)).child(old_tag(skin)))
            });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(4.0))
            .child(state)
            .child(name)
            .when(!card.message.is_empty(), |about| {
                about.child(message(card, skin))
            })
    }

    fn deeds(&self, card: &JobCard) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .children(
                [Some(&self.next), card.can_end.then_some(&self.cancel)]
                    .into_iter()
                    .flatten()
                    .map(|button| {
                        div()
                            .min_w_0()
                            .map(|place| {
                                if self.is_a_strip {
                                    place.flex_none().w(px(DEED))
                                } else {
                                    place.flex_1()
                                }
                            })
                            .child(button.clone())
                    }),
            )
            .children(self.way_to_the_viewer(card))
    }

    fn told(&self, card: &JobCard, skin: Skin) -> AnyElement {
        facts(
            "About the print",
            &card.facts,
            (!self.is_a_strip).then_some(FACTS_IN_A_COLUMN),
            if card.is_old { skin.muted } else { skin.text },
            skin,
        )
        .into_any_element()
    }

    fn strip(&self, card: &JobCard, skin: Skin) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(32.0))
            .child(self.picture(HERO_PICTURE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(32.0))
                            .child(self.about(card, skin))
                            .when(card.can_end, |head| head.child(self.how_far(card, skin))),
                    )
                    .child(self.told(card, skin))
                    .child(self.deeds(card)),
            )
    }

    fn stack(&self, card: &JobCard, skin: Skin) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.0))
                    .child(self.picture(STACKED_PICTURE))
                    .child(
                        self.about(card, skin)
                            .when(card.can_end, |about| about.child(self.how_far(card, skin))),
                    ),
            )
            .child(self.told(card, skin))
            .child(self.deeds(card))
    }

    fn how_far(&self, card: &JobCard, skin: Skin) -> AnyElement {
        let ink = if card.is_old { skin.muted } else { skin.text };
        let (size, height) = if self.is_a_strip {
            (60.0, 62.0)
        } else {
            (36.0, 42.0)
        };
        let left = card.left.clone().map(|left| {
            div()
                .flex()
                .items_baseline()
                .gap(px(5.0))
                .whitespace_nowrap()
                .text_color(skin.muted)
                .child(div().even_figures().text_color(ink).child(left))
                .child("left")
        });

        let share = div()
            .id("progress")
            .role(Role::ProgressIndicator)
            .aria_label("Print")
            .aria_numeric_value(card.progress * 100.0)
            .even_figures()
            .whitespace_nowrap()
            .font_weight(FontWeight::BOLD)
            .text_size(px(size))
            .line_height(px(height))
            .text_color(ink)
            .child(card.share.clone());

        div()
            .flex()
            .flex_none()
            .map(|far| {
                if self.is_a_strip {
                    far.flex_col().items_end()
                } else {
                    far.items_baseline().gap(px(16.0))
                }
            })
            .child(share)
            .children(left)
            .into_any_element()
    }

    fn way_to_the_viewer(&self, card: &JobCard) -> Option<impl IntoElement + use<>> {
        card.viewing
            .clone()
            .map(|path| self.viewer.small_button(path))
    }
}

fn message(card: &JobCard, skin: Skin) -> AnyElement {
    let message = div()
        .id("print-message")
        .text_size(px(13.0))
        .line_height(px(18.0))
        .child(card.message.clone());

    if card.can_end {
        message
            .line_clamp(2)
            .text_ellipsis()
            .text_color(skin.muted)
            .tooltip(Tooltip::build(card.message.clone(), None))
            .into_any_element()
    } else {
        message
            .max_h(px(LONGEST_MESSAGE))
            .overflow_y_scroll()
            .when(card.is_old, |message| message.text_color(skin.muted))
            .into_any_element()
    }
}

pub fn what_follows(afterwards: &Afterwards, call_off: Entity<ActionButton>) -> AnyElement {
    div()
        .debug_selector(|| "what follows the print".to_owned())
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(div().min_w_0().child(afterwards.words.clone()))
        .child(call_off)
        .into_any_element()
}

impl Render for PrintCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let card = self.card.get();

        let Some(card) = card.as_ref() else {
            let blank = *self.blank.get();

            return Card::new(DashboardCard::Print.title())
                .bare()
                .child(nothing_printing(blank, skin))
                .into_any_element();
        };

        let shown = if self.is_a_strip {
            self.strip(card, skin)
        } else {
            self.stack(card, skin)
        };

        Card::new(DashboardCard::Print.title())
            .bare()
            .child(
                div()
                    .relative()
                    .child(follow_the_width(Self::fit_into, cx))
                    .child(shown),
            )
            .when_some(card.afterwards.as_ref(), |view, afterwards| {
                view.child(what_follows(afterwards, self.call_off.clone()))
            })
            .when(self.leave_out.read(cx).has_a_list(), |view| {
                view.child(self.leave_out.clone())
            })
            .into_any_element()
    }
}

fn nothing_printing(blank: Blank, skin: Skin) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(24.0))
        .py(px(12.0))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(IDLE_PICTURE))
                .rounded(px(20.0))
                .bg(skin.panel)
                .child(Glyph::new(Icon::Printer).size(px(44.0)).colour(skin.muted)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(28.0))
                        .line_height(px(36.0))
                        .font_weight(FontWeight::BOLD)
                        .child(blank.title),
                )
                .child(div().text_color(skin.muted).child(blank.words)),
        )
}
