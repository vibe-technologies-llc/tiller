use gpui::{
    AnyElement, ClipboardItem, Context, Entity, FontWeight, IntoElement, Render, Window, div,
    prelude::*, px,
};
use tiller_client::format;

use super::clients::{Client, clients};
use crate::{
    assistant::{Assistant, Entry, shown},
    clock::{seconds_east, since_the_epoch},
    desk::Desk,
    preferences::{Allowed, SavedPrinter},
    ui::{
        fonts::MONO,
        parts::{
            button::{Button, Look},
            card::Card,
            choice::Choice,
            switch::Switch,
        },
        skin::Skin,
    },
};

const ENTRIES_SHOWN: usize = 30;
const LET_IN: &str = "Let an assistant in";
const WHAT_IT_IS: &str = "An AI assistant on this computer, such as Claude Code or Codex, can look at your printers \
     through tiller and suggest what to do. Whatever moves, heats or writes is asked here first, \
     in this window, and happens only if you allow it. The emergency stop alone goes without a \
     question.";
const A_WARNING: &str = "Whatever the assistant reads goes to the company that runs it. And tiller guards only what \
     goes through tiller: an assistant that may run programs or use the mouse on this computer \
     can do what you can.";
const GCODE_AS_TEXT: &str = "G-code as text";
const GCODE_NEEDS_ASKING: &str = "Only with “Asking”";
const GCODE_WORDS: &str = "It may also propose lines of G-code and new files. You see all of the text before you allow it.";
const NOTHING_ASKED: &str = "Nothing has been asked since tiller was opened.";
const KEPT_UNTIL_CLOSING: &str = "Kept until tiller closes.";

pub struct AssistantCard {
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    clients: Vec<Client>,
    copied: Option<usize>,
}

impl AssistantCard {
    pub fn new(desk: Entity<Desk>, assistant: Entity<Assistant>, cx: &mut Context<Self>) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();
        cx.observe(&assistant, |_, _, cx| cx.notify()).detach();

        Self {
            desk,
            assistant,
            clients: clients(),
            copied: None,
        }
    }

    fn printer(&self, index: usize, printer: &SavedPrinter, skin: Skin) -> impl IntoElement {
        let (choosing, switching) = (self.desk.clone(), self.desk.clone());
        let (address, same_address) = (printer.address.0.clone(), printer.address.0.clone());
        let chosen = Allowed::ALL
            .iter()
            .position(|allowed| *allowed == printer.assistant)
            .unwrap_or_default();
        let is_asking = printer.assistant == Allowed::Asking;

        let level = Choice::new(
            ("assistant-level", index),
            printer.name.clone(),
            Allowed::ALL.map(name_of),
            chosen,
            move |chosen, _, cx| {
                choosing.update(cx, |desk, cx| {
                    desk.allow_an_assistant(&address, Allowed::ALL[chosen], cx);
                });
            },
        )
        .named_beside();
        let gcode = Switch::new(
            ("assistant-gcode", index),
            format!("{GCODE_AS_TEXT} for {}", printer.name),
            printer.assistant_gcode,
            move |is_on, _, cx| {
                switching.update(cx, |desk, cx| {
                    desk.allow_an_assistant_gcode(&same_address, is_on, cx);
                });
            },
        )
        .named_beside()
        .refused((!is_asking).then_some(GCODE_NEEDS_ASKING));

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .pt(px(14.0))
            .border_t_1()
            .border_color(skin.border)
            .child(a_row(
                &printer.name,
                words_for(printer.assistant),
                level,
                skin,
            ))
            .child(a_row(GCODE_AS_TEXT, GCODE_WORDS, gcode, skin))
    }

    fn how_to_connect(&self, skin: Skin, cx: &mut Context<Self>) -> Card {
        let rows: Vec<_> = self
            .clients
            .iter()
            .enumerate()
            .map(|(index, client)| {
                let is_copied = self.copied == Some(index);
                let copy = Button::new(("copy", index), if is_copied { "Copied" } else { "Copy" })
                    .spoken(Some(format!("Copy the lines for {}", client.name).into()))
                    .on_press({
                        let (card, lines) = (cx.entity(), client.lines.clone());

                        move |_, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(lines.clone()));
                            card.update(cx, |card, cx| {
                                card.copied = Some(index);
                                cx.notify();
                            });
                        }
                    });

                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(a_row(client.name, client.place, copy, skin))
                    .child(
                        div()
                            .id(("lines", index))
                            .overflow_x_scroll()
                            .p(px(10.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(skin.border)
                            .bg(skin.ground)
                            .font_family(MONO)
                            .text_size(px(13.0))
                            .children(client.lines.lines().map(|line| {
                                div().whitespace_nowrap().child(line.replace(' ', "\u{a0}"))
                            })),
                    )
            })
            .collect();

        Card::new("Connect an assistant").children(rows)
    }

    fn asked(&self, skin: Skin, cx: &Context<Self>) -> Card {
        let now = since_the_epoch();
        let clock = self.desk.read(cx).units(cx).clock;

        let rows: Vec<_> = self
            .assistant
            .read(cx)
            .record()
            .take(ENTRIES_SHOWN)
            .map(|entry| {
                let at = format::clock(entry.at, now, clock, seconds_east);

                an_entry(entry, at, skin)
            })
            .collect();
        let is_empty = rows.is_empty();

        Card::new("What was asked")
            .children(rows)
            .child(div().text_color(skin.muted).child(if is_empty {
                NOTHING_ASKED
            } else {
                KEPT_UNTIL_CLOSING
            }))
    }
}

fn an_entry(entry: &Entry, at: String, skin: Skin) -> AnyElement {
    let outcome = entry.outcome.as_deref().unwrap_or("Under way");

    div()
        .id(("asked", entry.serial))
        .debug_selector(|| "asked".to_owned())
        .flex()
        .gap(px(12.0))
        .child(
            div()
                .flex_none()
                .font_family(MONO)
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(at),
        )
        .child(
            div().flex_1().min_w_0().child(shown(&entry.asked)).child(
                div()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(format!("{} · {outcome}", entry.client)),
            ),
        )
        .into_any_element()
}

fn a_row(name: &str, words: &str, control: impl IntoElement, skin: Skin) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(name.to_owned()))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(words.to_owned()),
                ),
        )
        .child(div().flex_none().child(control))
}

fn name_of(allowed: Allowed) -> &'static str {
    match allowed {
        Allowed::Nothing => "Nothing",
        Allowed::Reading => "Reading",
        Allowed::Asking => "Asking",
    }
}

fn words_for(allowed: Allowed) -> &'static str {
    match allowed {
        Allowed::Nothing => "It is not told that this printer exists.",
        Allowed::Reading => "It may read the printer's state and files, and stop it in danger.",
        Allowed::Asking => "It may also propose what to do. You are asked each time.",
    }
}

impl Render for AssistantCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let desk = self.desk.read(cx);
        let is_let_in = desk.lets_an_assistant_in();

        let printers: Vec<_> = desk
            .printers()
            .iter()
            .enumerate()
            .map(|(index, printer)| self.printer(index, printer, skin).into_any_element())
            .collect();
        let has_to_wait = self.assistant.read(cx).has_to_wait_for_a_person();

        let turning = self.desk.clone();
        let switch = Switch::new("let-in", LET_IN, is_let_in, move |is_on, _, cx| {
            turning.update(cx, |desk, cx| desk.let_an_assistant_in(is_on, cx));
        })
        .named_beside();
        let again = self.assistant.clone();
        let has_a_record = self.assistant.read(cx).record().next().is_some();
        let paused = has_to_wait.then(|| {
            a_row(
                "It asks no more",
                "Its last questions were refused or not answered.",
                Button::new("again", "Let it ask again")
                    .look(Look::Primary)
                    .on_press(move |_, cx| {
                        again.update(cx, Assistant::let_it_ask_again);
                    }),
                skin,
            )
        });

        let main = Card::new("Assistant")
            .child(a_row(LET_IN, WHAT_IT_IS, switch, skin))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(skin.muted)
                    .child(A_WARNING),
            )
            .children(paused)
            .when(is_let_in, |card| card.children(printers));

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .w_full()
            .child(main)
            .when(is_let_in, |cards| {
                cards.child(self.how_to_connect(skin, cx))
            })
            .when(is_let_in || has_a_record, |cards| {
                cards.child(self.asked(skin, cx))
            })
    }
}
