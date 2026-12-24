use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, Afterwards, Blank, Fact, JobCard};

use super::old_tag;
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        parts::{
            button::Look, card::Card, empty::Empty, icon::Icon, picture::Picture,
            progress::Progress, tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const PICTURE_SIDE: u32 = 120;
const DENSEST_SCREEN: u32 = 2;
const LONGEST_MESSAGE: f32 = 160.0;

pub struct PrintCard {
    card: Watch<Option<JobCard>>,
    blank: Watch<Blank>,
    pub picture: Entity<Picture>,
    next: Entity<ActionButton>,
    cancel: Entity<ActionButton>,
    call_off: Entity<ActionButton>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl PrintCard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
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
        });
        let button = |action, look, cx: &mut Context<Self>| {
            cx.new(|cx| ActionButton::new(controls.clone(), action, look, cx))
        };

        cx.observe_self(Self::offer_what_comes_next).detach();

        let mut print = Self {
            card: Watch::new(connection, Feed::Printer, cx, |session| {
                JobCard::of(session, seconds_east)
            }),
            blank: Watch::new(connection, Feed::Printer, cx, Blank::without_a_print),
            picture,
            next: button(Action::Pause, Look::Plain, cx),
            cancel: button(Action::Cancel, Look::Danger, cx),
            call_off: button(Action::CallOffPower, Look::Plain, cx),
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
        let look = match deed.action {
            Action::Pause => Look::Plain,
            _ => Look::Primary,
        };

        self.next.update(cx, |next, cx| {
            next.turn_into(deed.action, &deed.label, cx);
            next.dress(look, cx);
        });
    }

    fn about(&self, card: &JobCard, skin: Skin) -> AnyElement {
        let name = div()
            .id("print-name")
            .debug_selector(|| "print-name".to_owned())
            .text_size(px(18.0))
            .line_height(px(24.0))
            .font_weight(FontWeight::SEMIBOLD)
            .line_clamp(2)
            .text_ellipsis()
            .tooltip(Tooltip::build(card.name.clone(), None))
            .when(card.is_old, |name| name.text_color(skin.muted))
            .child(card.name.clone());
        let state = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(div().size(px(8.0)).rounded_full().bg(skin.tone(card.tone)))
            .child(card.headline);

        div()
            .flex()
            .gap(px(16.0))
            .child(
                div()
                    .flex_none()
                    .size(px(120.0))
                    .child(self.picture.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.0))
                    .child(name)
                    .child(state)
                    .when(!card.message.is_empty(), |about| {
                        about.child(message(card, skin))
                    }),
            )
            .into_any_element()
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

fn progress(card: &JobCard, skin: Skin) -> AnyElement {
    let ink = if card.is_old { skin.muted } else { skin.text };
    let left = card.left.clone().map(|left| {
        div()
            .flex()
            .items_baseline()
            .gap(px(6.0))
            .text_color(skin.muted)
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(18.0))
                    .text_color(ink)
                    .child(left),
            )
            .child("left")
    });

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .h(px(34.0))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(28.0))
                        .line_height(px(34.0))
                        .text_color(ink)
                        .child(card.share.clone()),
                )
                .children(left),
        )
        .child(Progress::new("Print", card.progress, card.tone).tall())
        .into_any_element()
}

fn facts(card: &JobCard, skin: Skin) -> AnyElement {
    let ink = if card.is_old { skin.muted } else { skin.text };
    let facts = card.facts.iter().map(|Fact { label, value }| {
        div()
            .id(SharedString::from(*label))
            .role(Role::ListItem)
            .aria_label(format!("{label}: {value}"))
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(skin.muted)
                    .child(*label),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(13.0))
                    .text_color(ink)
                    .child(value.clone()),
            )
    });

    div()
        .id("facts")
        .role(Role::List)
        .aria_label("About the print")
        .grid()
        .grid_cols(2)
        .gap(px(12.0))
        .children(facts)
        .into_any_element()
}

fn what_follows(afterwards: &Afterwards, call_off: Entity<ActionButton>) -> AnyElement {
    div()
        .debug_selector(|| "what follows the print".to_owned())
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(div().min_w_0().child(afterwards.words))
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

            return Card::new("Print")
                .child(Empty::new(Icon::Printer, blank.title, blank.words).in_a_card());
        };

        Card::new("Print")
            .when(card.is_old, |view| view.tool(old_tag(skin)))
            .child(self.about(card, skin))
            .when(card.can_end, |view| view.child(progress(card, skin)))
            .child(facts(card, skin))
            .when_some(card.afterwards.as_ref(), |view, afterwards| {
                view.child(what_follows(afterwards, self.call_off.clone()))
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(self.next.clone())
                    .when(card.can_end, |buttons| buttons.child(self.cancel.clone())),
            )
    }
}
