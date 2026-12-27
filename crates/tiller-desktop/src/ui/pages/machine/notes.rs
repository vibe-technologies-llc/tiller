use gpui::{Context, Entity, FontWeight, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{MachineNote, Tone};

use super::GAP;
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        parts::icon::{Glyph, Icon},
        skin::Skin,
    },
};

const BETWEEN_NOTES: f32 = 8.0;

pub struct Notes {
    notes: Watch<Vec<MachineNote>>,
}

impl Notes {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        Self {
            notes: Watch::new(connection, Feed::Printer, cx, MachineNote::all),
        }
    }
}

pub fn note_line(note: &MachineNote, skin: Skin) -> impl IntoElement + use<> {
    let ink = skin.tone(note.tone);
    let icon = if note.tone == Tone::Quiet {
        Icon::Waiting
    } else {
        Icon::Warning
    };
    let selector = format!("note {}", note.title);

    div()
        .debug_selector(|| selector)
        .flex()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(ink)
        .bg(skin.panel)
        .child(Glyph::new(icon).colour(ink))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(note.title.clone()),
                )
                .child(note.words.clone()),
        )
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let notes = self.notes.get();

        let lines = notes.iter().enumerate().map(|(index, note)| {
            div()
                .id(("note", index))
                .role(Role::ListItem)
                .aria_label(format!("{}. {}", note.title, note.words))
                .child(note_line(note, skin))
        });

        div()
            .id("notes")
            .role(Role::List)
            .aria_label(MachineNote::TITLE)
            .w_full()
            .flex()
            .flex_col()
            .gap(px(BETWEEN_NOTES))
            .children(lines)
            .when(!notes.is_empty(), |list| list.pb(px(GAP)))
    }
}
