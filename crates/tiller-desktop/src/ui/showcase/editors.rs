use gpui::{AnyElement, Context, Entity, IntoElement as _, Window, div, prelude::*, px};
use tiller_client::{
    CheckRow, Editor, EditorBlank, OwnTestRow, Session, SessionOptions, ShownSaving,
};
use tiller_protocol::calls::server::ClientKind;

use super::Showcase;
use crate::{
    editing::Editing,
    ui::{
        pages::{EditorRoom, Paper, check_line, no_text, own_test_line, saving_line},
        parts::{card::Card, switch::Switch},
        skin::Skin,
    },
};

const HEIGHT: f32 = 420.0;
const CHECKS_SHOWN: usize = 2;
const OWN_TEST: &str = "Nozzle at most 260 °C";

pub struct EditedExample {
    name: &'static str,
    paper: Entity<Paper>,
}

pub fn editors(window: &mut Window, cx: &mut Context<Showcase>) -> Vec<EditedExample> {
    Editor::examples()
        .into_iter()
        .map(|(name, editor)| {
            let editing = cx.new(|_| Editing::an_example(editor));

            EditedExample {
                name,
                paper: cx.new(|cx| Paper::new(&editing, EditorRoom::Narrow, None, window, cx)),
            }
        })
        .collect()
}

pub fn shown(edited: &[EditedExample], skin: Skin) -> Vec<AnyElement> {
    let open = edited.iter().map(|example| {
        Card::new(example.name)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .h(px(HEIGHT))
                    .child(example.paper.clone()),
            )
            .into_any_element()
    });
    let blanks = EditorBlank::examples().map(|blank| no_text(&blank, |_, _| {}, skin));
    let savings = ShownSaving::examples().map(|saving| saving_line(&saving, skin));

    open.chain([
        Card::new("No text to edit")
            .children(blanks)
            .into_any_element(),
        Card::new("Saving a text")
            .children(savings)
            .into_any_element(),
        checks(skin).into_any_element(),
    ])
    .collect()
}

fn checks(skin: Skin) -> Card {
    let session = Session::new(SessionOptions::new("example", "1", ClientKind::Desktop));
    let rows = CheckRow::all(&session);

    let checks: Vec<_> = rows
        .iter()
        .take(CHECKS_SHOWN)
        .map(|row| {
            let switch = Switch::new(row.title, row.title, row.is_on, |_, _, _| {});

            check_line(row, switch, skin)
        })
        .collect();
    let own = rows.first().map(|row| OwnTestRow {
        title: OWN_TEST.to_owned(),
        deletion: row.press.clone(),
    });

    Card::new("Checks")
        .children(checks)
        .children(own.map(|own| own_test_line(&own, None, |_, _| {})))
}
