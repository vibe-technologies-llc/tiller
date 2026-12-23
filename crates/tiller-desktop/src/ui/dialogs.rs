use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Window, div, prelude::*, px,
};
use tiller_link::Address;

use crate::{
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        adding::{Adding, AddingEvent},
        controls::question_body,
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const FORGOTTEN: &str = "tiller forgets its address. Nothing changes on the printer.";

struct Renaming {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    name: Entity<TextField>,
}

struct Removing {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    no: FocusHandle,
}

pub fn ask_for_a_printer(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| Adding::new(desk.clone(), true, window, cx));
    let first = form.focus_handle(cx);
    let around = overlays.clone();

    window
        .subscribe(&form, cx, move |_, _: &AddingEvent, window, cx| {
            around.update(cx, |overlays, cx| overlays.close(window, cx));
        })
        .detach();
    overlays.update(cx, |overlays, cx| {
        overlays.open("Add a printer", form, &first, window, cx);
    });
}

pub fn ask_for_a_name(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let name = cx.new(|cx| {
        let mut name = TextField::new("Name", printer.address.0.host().to_owned(), window, cx);

        name.set_text(printer.name.clone(), cx);
        name
    });
    let first = name.focus_handle(cx);

    let form = cx.new(|_| Renaming {
        desk: desk.clone(),
        overlays: overlays.clone(),
        address: printer.address.0.clone(),
        name: name.clone(),
    });
    let typed_in = form.downgrade();

    window
        .subscribe(&name, cx, move |_, event, window, cx| {
            if *event == TextFieldEvent::Submitted {
                let _the_form_may_be_gone = typed_in.update(cx, |form, cx| form.rename(window, cx));
            }
        })
        .detach();
    overlays.update(cx, |overlays, cx| {
        overlays.open(format!("Rename {}", printer.name), form, &first, window, cx);
    });
}

pub fn ask_before_removing(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let question = cx.new(|cx| Removing {
        desk: desk.clone(),
        overlays: overlays.clone(),
        address: printer.address.0.clone(),
        no: cx.focus_handle().tab_stop(true),
    });
    let first = question.read(cx).no.clone();

    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("Remove {}?", printer.name),
            question,
            &first,
            window,
            cx,
        );
    });
}

impl Renaming {
    fn rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.name.read(cx).text().trim().to_owned();
        let name = if typed.is_empty() {
            self.address.host().to_owned()
        } else {
            typed
        };

        self.desk
            .update(cx, |desk, cx| desk.rename(&self.address, &name, cx));
        self.overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

impl Render for Renaming {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = cx.entity();
        let overlays = self.overlays.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Labelled::new("Name", &self.name))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(Button::new("back", "Back").on_press(move |window, cx| {
                        overlays.update(cx, |overlays, cx| overlays.close(window, cx));
                    }))
                    .child(
                        Button::new("rename", "Rename")
                            .look(Look::Primary)
                            .on_press(move |window, cx| {
                                form.update(cx, |form, cx| form.rename(window, cx));
                            }),
                    ),
            )
    }
}

impl Render for Removing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.overlays.clone();
        let asked = cx.entity();

        let no = Button::new("no", "Keep it")
            .focus(&self.no)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });
        let yes = Button::new("yes", "Remove")
            .look(Look::Danger)
            .on_press(move |window, cx| {
                asked.update(cx, |asked, cx| {
                    asked
                        .overlays
                        .update(cx, |overlays, cx| overlays.close(window, cx));
                    asked
                        .desk
                        .update(cx, |desk, cx| desk.remove(&asked.address, cx));
                });
            });

        question_body(FORGOTTEN, no, yes, Skin::of(cx))
    }
}
