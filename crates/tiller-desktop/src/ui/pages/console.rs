use std::{cell::Cell, rc::Rc};

use gpui::{Context, Entity, IntoElement, Render, StyleRefinement, Window, div, prelude::*, px};
use tiller_client::{Blank, ConsoleFilter, ConsoleFilters, Icon, Page, Reason, Topic, Vocabulary};

use super::title;
use crate::{
    connection::{Connection, Heard},
    ui::{
        controls::Controls,
        parts::{
            command_line::{CommandField, Draft},
            empty::Empty,
            log::{Log, Reused},
            toggle::{Toggle, explanation},
        },
        skin::Skin,
    },
};

const LOWEST: f32 = 240.0;

#[derive(Clone, Default)]
pub struct ConsoleDesk {
    line: Draft,
    filters: Rc<Cell<ConsoleFilters>>,
}

pub struct Console {
    connection: Entity<Connection>,
    filters: Rc<Cell<ConsoleFilters>>,
    log: Entity<Log>,
    field: Entity<CommandField>,
    blank: Blank,
}

impl Console {
    pub fn new(
        controls: &Controls,
        desk: ConsoleDesk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = controls.connection.clone();
        let (knowing, sending) = (connection.clone(), connection.clone());

        let log = cx.new(|cx| Log::new(Page::Console.title(), cx));
        let field = cx.new(|cx| {
            CommandField::new(
                desk.line,
                move |cx| knowing.read(cx).read(Vocabulary::of),
                move |script, cx| {
                    sending.update(cx, |connection, cx| connection.send_typed(script, cx))
                },
                window,
                cx,
            )
        });

        cx.subscribe(&connection, |console, _, Heard(changes), cx| {
            if changes.is_about(Topic::Console) {
                console.fill(cx);
            }

            console.look_at_the_connection(cx);
        })
        .detach();
        cx.subscribe_in(&log, window, |console, _, Reused(text), window, cx| {
            console
                .field
                .update(cx, |field, cx| field.reuse(text, window, cx));
        })
        .detach();

        let mut console = Self {
            blank: connection.read(cx).read(Blank::without_lines),
            connection,
            filters: desk.filters,
            log,
            field,
        };

        console.fill(cx);
        console.look_at_the_connection(cx);
        console
    }

    fn fill(&self, cx: &mut Context<Self>) {
        let filters = self.filters.get();
        let connection = self.connection.clone();
        let was_empty = self.log.read(cx).is_empty();

        self.log.update(cx, |log, cx| {
            let lines: Vec<_> = connection.read(cx).read(|session| {
                session
                    .console()
                    .entries()
                    .filter(|entry| filters.show(entry))
                    .cloned()
                    .collect()
            });

            log.show(lines.iter(), cx);
        });

        if self.log.read(cx).is_empty() != was_empty {
            cx.notify();
        }
    }

    fn look_at_the_connection(&mut self, cx: &mut Context<Self>) {
        let (refused, blank, clock) = self.connection.read(cx).read(|session| {
            let refused = session.refuses_what_is_typed();

            (
                refused.as_ref().map(Reason::to_string),
                Blank::without_lines(session),
                session.units().clock,
            )
        });

        self.log.update(cx, |log, cx| log.tell_the_time(clock, cx));

        self.field
            .update(cx, |field, cx| field.refuse(refused.map(Into::into), cx));

        if self.blank != blank {
            self.blank = blank;
            cx.notify();
        }
    }

    fn turn(&mut self, filter: ConsoleFilter, is_on: bool, cx: &mut Context<Self>) {
        let mut filters = self.filters.get();

        filters.turn(filter, is_on);
        self.filters.set(filters);
        self.fill(cx);
        cx.notify();
    }

    fn toggles(&self, cx: &Context<Self>) -> impl Iterator<Item = Toggle> {
        let filters = self.filters.get();
        let console = cx.entity();

        ConsoleFilter::ALL.into_iter().map(move |filter| {
            let console = console.clone();

            Toggle::new(
                filter.label(),
                filter.label(),
                filters.is_on(filter),
                move |is_on, _, cx| {
                    console.update(cx, |console, cx| console.turn(filter, is_on, cx));
                },
            )
            .about(filter.about())
        })
    }

    #[cfg(test)]
    pub fn log(&self) -> &Entity<Log> {
        &self.log
    }

    #[cfg(test)]
    pub fn typed(&self, cx: &gpui::App) -> String {
        self.field.read(cx).typed()
    }
}

impl Render for Console {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_empty = self.log.read(cx).is_empty();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(LOWEST))
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(title(Page::Console.title()))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.0))
                                    .children(self.toggles(cx)),
                            ),
                    )
                    .children(
                        ConsoleFilter::ALL
                            .into_iter()
                            .filter_map(ConsoleFilter::about)
                            .map(|words| explanation(words, skin).text_right()),
                    ),
            )
            .child(div().flex_1().min_h_0().w_full().map(|place| {
                if is_empty {
                    place
                        .flex()
                        .flex_col()
                        .justify_center()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(skin.border)
                        .bg(skin.panel)
                        .child(
                            Empty::new(Icon::Console, self.blank.title, self.blank.words)
                                .in_a_card(),
                        )
                } else {
                    place.relative().child(
                        div().absolute().inset_0().child(
                            self.log
                                .clone()
                                .cached(StyleRefinement::default().size_full()),
                        ),
                    )
                }
            }))
            .child(self.field.clone())
    }
}
