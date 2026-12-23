use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, MouseButton, Render, Role,
    ScrollHandle, SharedString, Window, deferred, div, prelude::*, px,
};
use tiller_client::{CommandLine, Completion, Vocabulary};

use crate::ui::{
    fonts::MONO,
    keys::{self, COMMAND_LINE},
    parts::{
        button::{Button, Look},
        text_field::{Lettering, TextField, TextFieldEvent},
    },
    skin::Skin,
};

const HEIGHT: f32 = 36.0;
const ROW: f32 = 36.0;
const ROWS_SEEN: f32 = 7.5;
const ROOM_FOR_THE_NAME: f32 = 260.0;
const ABOVE_THE_PAGE: usize = 15;

pub type Draft = Rc<RefCell<CommandLine>>;

type Know = Box<dyn Fn(&App) -> Vocabulary>;
type OnSend = Box<dyn Fn(&str, &mut App) -> bool>;

pub struct CommandField {
    line: Draft,
    know: Know,
    text: Entity<TextField>,
    refused: Option<SharedString>,
    scroll: ScrollHandle,
    on_send: OnSend,
}

impl Focusable for CommandField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl CommandField {
    pub fn new(
        line: Draft,
        know: impl Fn(&App) -> Vocabulary + 'static,
        on_send: impl Fn(&str, &mut App) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            TextField::new(CommandLine::LABEL, CommandLine::PLACEHOLDER, window, cx)
                .lettering(Lettering::Code)
        });

        cx.subscribe(&text, |field, text, event, cx| match event {
            TextFieldEvent::Changed => {
                let vocabulary = (field.know)(cx);
                let text = text.read(cx);

                field
                    .line
                    .borrow_mut()
                    .typed(text.text(), text.cursor(), &vocabulary);
                field.changed(cx);
            }

            TextFieldEvent::Submitted => field.enter(cx),

            TextFieldEvent::Left => {
                field.line.borrow_mut().close();
                field.changed(cx);
            }
        })
        .detach();

        let mut field = Self {
            line,
            know: Box::new(know),
            text,
            refused: None,
            scroll: ScrollHandle::new(),
            on_send: Box::new(on_send),
        };

        field.line.borrow_mut().close();
        field.write(cx);
        field
    }

    pub fn refuse(&mut self, reason: Option<SharedString>, cx: &mut Context<Self>) {
        if self.refused != reason {
            self.refused = reason;
            cx.notify();
        }
    }

    pub fn reuse(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.line.borrow_mut().put(text);
        self.write(cx);
        window.focus(&self.text.focus_handle(cx), cx);
    }

    #[cfg(test)]
    pub fn typed(&self) -> String {
        self.line.borrow().text().to_owned()
    }

    fn change(
        &mut self,
        change: impl FnOnce(&mut CommandLine, &Vocabulary) -> bool,
        cx: &mut Context<Self>,
    ) {
        let vocabulary = (self.know)(cx);
        let is_taken = change(&mut self.line.borrow_mut(), &vocabulary);

        if is_taken {
            self.write(cx);
        } else {
            cx.propagate();
        }
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        let vocabulary = (self.know)(cx);
        let script = self.line.borrow_mut().enter(&vocabulary);

        if script.is_some_and(|script| (self.on_send)(&script, cx)) {
            self.line.borrow_mut().sent();
        }

        self.write(cx);
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.line.borrow_mut().close();
        self.enter(cx);
        window.focus(&self.text.focus_handle(cx), cx);
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let line = Rc::clone(&self.line);

        self.text.update(cx, |text, cx| {
            let line = line.borrow();

            text.write(line.text(), line.cursor(), cx);
        });
        self.changed(cx);
    }

    fn changed(&self, cx: &mut Context<Self>) {
        let line = self.line.borrow();
        let reached = line
            .reached()
            .and_then(|reached| line.completions().get(reached))
            .map(|completion| format!("{}. {}", completion.name, completion.words));

        self.text.update(cx, |text, cx| {
            text.describe(reached.or_else(|| line.in_words()), cx);
        });
        self.scroll
            .scroll_to_item(line.reached().unwrap_or_default());
        cx.notify();
    }

    fn suggestions(&self, skin: Skin, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let line = self.line.borrow();
        let rows: Vec<_> = line
            .completions()
            .iter()
            .enumerate()
            .map(|(index, completion)| {
                suggestion(index, completion, line.reached() == Some(index), skin).on_click(
                    cx.listener(move |field, _, _, cx| {
                        field.change(|line, vocabulary| line.take(index, vocabulary), cx);
                    }),
                )
            })
            .collect();

        deferred(
            div()
                .id("suggestions")
                .role(Role::ListBox)
                .aria_label(CommandLine::SUGGESTIONS)
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .absolute()
                .bottom(px(HEIGHT + 4.0))
                .left_0()
                .right_0()
                .max_h(px(ROW * ROWS_SEEN))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .p(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.raised)
                .children(rows),
        )
        .with_priority(ABOVE_THE_PAGE)
    }
}

fn suggestion(
    index: usize,
    completion: &Completion,
    is_reached: bool,
    skin: Skin,
) -> gpui::Stateful<gpui::Div> {
    let [before, found, after] = completion.around_the_found().map(str::to_owned);
    let selector = format!("suggestion {}", completion.name);

    div()
        .id(index)
        .debug_selector(|| selector)
        .role(Role::ListBoxOption)
        .aria_label(format!("{}. {}", completion.name, completion.words))
        .aria_selected(is_reached)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.0))
        .w_full()
        .h(px(ROW))
        .px(px(12.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(if is_reached { skin.accent } else { skin.raised })
        .when(is_reached, |row| row.bg(skin.hover))
        .cursor_pointer()
        .hover(|row| row.bg(skin.hover))
        .child(
            div()
                .flex()
                .flex_none()
                .w(px(ROOM_FOR_THE_NAME))
                .overflow_hidden()
                .font_family(MONO)
                .text_size(px(13.0))
                .child(before)
                .child(
                    div()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(skin.accent)
                        .child(found),
                )
                .child(after),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(completion.words.clone()),
        )
}

impl Render for CommandField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.text.focus_handle(cx).is_focused(window);
        let is_open = !self.line.borrow().completions().is_empty();
        let field = cx.entity();

        div()
            .id("command-line")
            .key_context(COMMAND_LINE)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .w_full()
            .h(px(HEIGHT))
            .on_action(cx.listener(|field, _: &keys::Previous, _, cx| {
                field.change(
                    |line, vocabulary| {
                        line.up(vocabulary);
                        true
                    },
                    cx,
                );
            }))
            .on_action(cx.listener(|field, _: &keys::Next, _, cx| {
                field.change(
                    |line, vocabulary| {
                        line.down(vocabulary);
                        true
                    },
                    cx,
                );
            }))
            .on_action(cx.listener(|field, _: &keys::Choose, _, cx| {
                field.change(CommandLine::complete, cx);
            }))
            .on_action(cx.listener(|field, _: &keys::Dismiss, _, cx| {
                field.change(|line, _| line.close(), cx);
            }))
            .children(is_open.then(|| self.suggestions(skin, cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if is_focused { skin.accent } else { skin.border })
                    .bg(skin.panel)
                    .child(self.text.clone()),
            )
            .child(
                Button::new("send", CommandLine::SEND)
                    .look(Look::Primary)
                    .refused(self.refused.clone())
                    .on_press(move |window, cx| {
                        field.update(cx, |field, cx| field.send(window, cx));
                    }),
            )
    }
}
