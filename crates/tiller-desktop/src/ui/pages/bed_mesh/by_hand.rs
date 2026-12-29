use gpui::{
    Context, Div, Entity, FontWeight, IntoElement, Render, Role, Subscription, Window, div,
    prelude::*, px,
};
use tiller_client::{ByHand, HandButton, Page, Topic};
use tiller_protocol::objects::MANUAL_PROBE;

use crate::{
    connection::{Connection, Feed, Heard},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        parts::{
            button::{Button, Look},
            card::Card,
            sight::{KeepsInSight as _, a_stop},
        },
        skin::Skin,
    },
};

pub struct ByHandCard {
    shown: ByHand,
    lower_steps: Vec<Entity<ActionButton>>,
    raise_steps: Vec<Entity<ActionButton>>,
    bisect_down: Entity<ActionButton>,
    bisect_up: Entity<ActionButton>,
    accept: Entity<ActionButton>,
    abort: Entity<ActionButton>,
    _following: Subscription,
}

impl ByHandCard {
    pub fn new(controls: &Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let shown = connection.read(cx).read(ByHand::of);

        let make = |button: &HandButton, look: Look, cx: &mut Context<Self>| {
            cx.new(|cx| {
                ActionButton::new(controls.clone(), button.action.clone(), look, cx)
                    .named(button.label.clone(), button.spoken.clone())
            })
        };

        let lower_steps = shown
            .lower_steps
            .iter()
            .map(|button| make(button, Look::Plain, cx))
            .collect();
        let raise_steps = shown
            .raise_steps
            .iter()
            .map(|button| make(button, Look::Plain, cx))
            .collect();
        let bisect_down = make(&shown.bisect_down, Look::Plain, cx);
        let bisect_up = make(&shown.bisect_up, Look::Plain, cx);
        let accept = make(&shown.accept, Look::Primary, cx);
        let abort = make(&shown.abort, Look::Plain, cx);

        Self {
            shown,
            lower_steps,
            raise_steps,
            bisect_down,
            bisect_up,
            accept,
            abort,
            _following: cx.subscribe(connection, |card, connection, Heard(changes), cx| {
                if Feed::Object(MANUAL_PROBE.to_owned()).is_touched_by(changes)
                    || Feed::Printer.is_touched_by(changes)
                    || changes.is_about(Topic::Mesh)
                {
                    card.look_again(&connection, cx);
                }
            }),
        }
    }

    pub fn is_active(&self) -> bool {
        self.shown.is_active
    }

    fn look_again(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let shown = connection.read(cx).read(ByHand::of);

        if self.shown != shown {
            self.shown = shown;
            cx.notify();
        }
    }
}

impl Render for ByHandCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.shown.is_active {
            return div();
        }

        let skin = Skin::of(cx);
        let lower_row = button_row(
            ByHand::LOWER_LABEL,
            self.lower_steps
                .iter()
                .cloned()
                .map(IntoElement::into_any_element),
            skin,
        );
        let raise_row = button_row(
            ByHand::RAISE_LABEL,
            self.raise_steps
                .iter()
                .cloned()
                .map(IntoElement::into_any_element),
            skin,
        );
        let bisect_row = button_row(
            ByHand::HALFWAY_LABEL,
            [self.bisect_down.clone(), self.bisect_up.clone()]
                .into_iter()
                .map(IntoElement::into_any_element),
            skin,
        );
        let finish_row = div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(self.accept.clone())
            .child(self.abort.clone());

        div()
            .when(self.shown.is_old, |card| card.opacity(0.72))
            .child(body_card(
                ByHand::TITLE,
                &self.shown,
                lower_row,
                raise_row,
                bisect_row,
                finish_row,
                skin,
            ))
    }
}

pub struct ByHandBar {
    desk: Entity<Desk>,
    shown: ByHand,
    _following: Subscription,
}

impl ByHandBar {
    pub fn new(controls: &Controls, desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let shown = connection.read(cx).read(ByHand::of);

        Self {
            desk: desk.clone(),
            shown,
            _following: cx.subscribe(connection, |bar, connection, Heard(changes), cx| {
                if Feed::Object(MANUAL_PROBE.to_owned()).is_touched_by(changes)
                    || Feed::Printer.is_touched_by(changes)
                    || changes.is_about(Topic::Mesh)
                {
                    let shown = connection.read(cx).read(ByHand::of);

                    if bar.shown != shown {
                        bar.shown = shown;
                        cx.notify();
                    }
                }
            }),
        }
    }
}

impl Render for ByHandBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.shown.is_active {
            return div();
        }

        let skin = Skin::of(cx);
        let desk = self.desk.clone();
        let stop = a_stop("by-hand-bar-stop", window, cx);
        let summary = self.shown.bar_summary();

        div()
            .pb(px(16.0))
            .when(self.shown.is_old, |bar| bar.opacity(0.72))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_x(px(16.0))
                    .gap_y(px(8.0))
                    .px(px(16.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(skin.panel)
                    .border_1()
                    .border_color(skin.accent)
                    .child(
                        div()
                            .even_figures()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(summary),
                    )
                    .child(
                        div()
                            .id("by-hand-bar-open")
                            .debug_selector(|| "by-hand-bar-open".to_owned())
                            .keeps_in_sight(&stop)
                            .role(Role::Link)
                            .cursor_pointer()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(skin.accent)
                            .focus_visible(|link| skin.ring(link))
                            .on_click(move |_, _, cx| {
                                desk.update(cx, |desk, cx| desk.open_page(Page::BedMesh, cx));
                            })
                            .child(ByHand::BAR_OPEN),
                    ),
            )
    }
}

pub fn by_hand_sample(title: &'static str, shown: &ByHand, skin: Skin) -> Card {
    let sample = |prefix: &str, index: usize, button: &HandButton, look: Look| {
        Button::new(format!("sample-{prefix}-{index}"), button.label.clone())
            .spoken(Some(button.spoken.clone().into()))
            .look(look)
            .refused(button.refusal.clone())
            .into_any_element()
    };

    let lower_row = button_row(
        ByHand::LOWER_LABEL,
        shown
            .lower_steps
            .iter()
            .enumerate()
            .map(|(index, button)| sample("lower", index, button, Look::Plain)),
        skin,
    );
    let raise_row = button_row(
        ByHand::RAISE_LABEL,
        shown
            .raise_steps
            .iter()
            .enumerate()
            .map(|(index, button)| sample("raise", index, button, Look::Plain)),
        skin,
    );
    let bisect_row = button_row(
        ByHand::HALFWAY_LABEL,
        [
            sample("bisect", 0, &shown.bisect_down, Look::Plain),
            sample("bisect", 1, &shown.bisect_up, Look::Plain),
        ],
        skin,
    );
    let finish_row = div()
        .flex()
        .flex_wrap()
        .gap(px(8.0))
        .child(sample("finish", 0, &shown.accept, Look::Primary))
        .child(sample("finish", 1, &shown.abort, Look::Plain));

    body_card(
        title, shown, lower_row, raise_row, bisect_row, finish_row, skin,
    )
}

fn body_card(
    title: &'static str,
    shown: &ByHand,
    lower_row: Div,
    raise_row: Div,
    bisect_row: Div,
    finish_row: Div,
    skin: Skin,
) -> Card {
    let lower = shown.lower.clone().unwrap_or_else(|| "–".to_owned());
    let upper = shown.upper.clone().unwrap_or_else(|| "–".to_owned());

    let heights = div()
        .flex()
        .items_end()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .child(bound(ByHand::BELOW_LABEL, lower, skin))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(skin.muted)
                        .child(ByHand::CURRENT_LABEL),
                )
                .child(
                    div()
                        .even_figures()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(shown.height.clone()),
                ),
        )
        .child(bound(ByHand::ABOVE_LABEL, upper, skin).items_end());

    Card::new(title)
        .children(
            shown
                .shared_refusal
                .clone()
                .map(|reason| div().text_color(skin.muted).child(reason)),
        )
        .children(shown.point.map(|point| {
            div()
                .even_figures()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.accent)
                .child(point.words())
        }))
        .child(heights)
        .child(div().text_color(skin.muted).child(ByHand::GUIDE))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(lower_row)
                .child(raise_row)
                .child(bisect_row),
        )
        .child(finish_row)
        .child(div().text_color(skin.muted).child(ByHand::AFTER_ACCEPT))
}

fn bound(label: &'static str, value: String, skin: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .child(label),
        )
        .child(div().even_figures().child(value))
}

fn button_row(
    label: &'static str,
    buttons: impl IntoIterator<Item = gpui::AnyElement>,
    skin: Skin,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(skin.muted)
                .child(label),
        )
        .child(div().flex().flex_wrap().gap(px(8.0)).children(buttons))
}
