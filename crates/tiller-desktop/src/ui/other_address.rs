use gpui::{App, Context, Entity, Focusable, IntoElement, Render, Window, div, prelude::*, px};
use tiller_link::Address;

use crate::{
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
    },
};

const NOT_AN_ADDRESS: &str = "This is not an address of a printer.";
const NOT_PROTECTED: &str =
    "From outside only an address with https:// will do, since others can read along.";
const HOME_HELP: &str = "The printer's own address in the network at home, such as 192.168.1.20 or \
                         voron.local. tiller takes it whenever it answers. Leave it empty to have \
                         none.";
const OUTSIDE_HELP: &str = "The name Cloudflare serves the printer under, such as \
                            printer.example.com. tiller goes there when the printer does not \
                            answer at home. Leave it empty to have none.";

struct OtherAddress {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    printer: SavedPrinter,
    field: Entity<TextField>,
    problem: Option<String>,
}

pub fn title_of_the_other_address(printer: &SavedPrinter) -> &'static str {
    if printer.is_outside {
        "Address at home"
    } else {
        "Address from outside"
    }
}

pub fn ask_for_the_other_address(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let title = title_of_the_other_address(printer);
    let example = if printer.is_outside {
        "voron.local"
    } else {
        "printer.example.com"
    };

    let field = cx.new(|cx| {
        let mut field = TextField::new(title, example, window, cx);

        if let Some(other) = &printer.other {
            field.set_text(other.0.to_string(), cx);
        }

        field
    });
    let first = field.focus_handle(cx);

    let form = cx.new(|_| OtherAddress {
        desk: desk.clone(),
        overlays: overlays.clone(),
        printer: printer.clone(),
        field: field.clone(),
        problem: None,
    });
    let typed_in = form.downgrade();

    window
        .subscribe(&field, cx, move |_, event, window, cx| {
            let _the_form_may_be_gone = typed_in.update(cx, |form, cx| match event {
                TextFieldEvent::Submitted => form.submit(window, cx),
                TextFieldEvent::Left => {}

                TextFieldEvent::Changed => {
                    form.problem = None;
                    cx.notify();
                }
            });
        })
        .detach();
    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("{title} of {}", printer.name),
            form,
            &first,
            window,
            cx,
        );
    });
}

impl OtherAddress {
    fn typed(&self, cx: &App) -> Result<Option<Address>, String> {
        let typed = self.field.read(cx).text().trim().to_owned();

        if typed.is_empty() {
            return Ok(None);
        }

        let has_a_scheme = typed.contains("://");
        let typed = if has_a_scheme || self.printer.is_outside {
            typed
        } else {
            format!("https://{typed}")
        };
        let address: Address = typed.parse().map_err(|_| NOT_AN_ADDRESS.to_owned())?;

        if !self.printer.is_outside && !address.is_protected_on_the_way() {
            return Err(NOT_PROTECTED.to_owned());
        }

        let taken_by =
            self.desk.read(cx).is_known(&address).filter(|known| {
                known.address != self.printer.address || address == known.address.0
            });

        match taken_by {
            Some(known) => Err(format!("{} is already at this address.", known.name)),
            None => Ok(Some(address)),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.typed(cx) {
            Err(problem) => {
                self.problem = Some(problem);
                cx.notify();
            }

            Ok(other) => {
                self.overlays
                    .update(cx, |overlays, cx| overlays.close(window, cx));
                self.desk.update(cx, |desk, cx| {
                    desk.take_the_other_way(&self.printer.address.0, other, cx);
                });
            }
        }
    }
}

impl Render for OtherAddress {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = cx.entity();
        let overlays = self.overlays.clone();
        let help = if self.printer.is_outside {
            HOME_HELP
        } else {
            OUTSIDE_HELP
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                Labelled::new(title_of_the_other_address(&self.printer), &self.field)
                    .problem(self.problem.clone())
                    .help(help),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(Button::new("back", "Back").on_press(move |window, cx| {
                        overlays.update(cx, |overlays, cx| overlays.close(window, cx));
                    }))
                    .child(Button::new("save", "Save").look(Look::Primary).on_press(
                        move |window, cx| {
                            form.update(cx, |form, cx| form.submit(window, cx));
                        },
                    )),
            )
    }
}
