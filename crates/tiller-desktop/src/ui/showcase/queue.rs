use gpui::{div, prelude::*, px};
use tiller_client::{FileKind, QueueRow};

use crate::ui::{
    pages::{Room, picture_of, queue_line},
    parts::card::Card,
    skin::Skin,
};

const WIDTH: f32 = 900.0;

pub fn queue(skin: Skin) -> Card {
    let rows = [
        row("bracket.gcode", 1, Some("Being started"), true),
        row("benchy.gcode", 3, Some("Next"), false),
        row("a_rather_long_name_for_a_clip_v12.gcode", 1, None, false),
    ];
    let lines = |room: Room| {
        rows.clone().map(|row| {
            let reason = row
                .is_being_started
                .then(|| "bracket.gcode is being started".to_owned());

            div()
                .id(row.name.clone())
                .h(px(72.0))
                .flex()
                .child(queue_line(
                    &row,
                    picture_of(FileKind::Gcode, skin),
                    room,
                    &[reason.clone(), reason],
                    |_, _, _| {},
                    skin,
                ))
        })
    };

    Card::new("What is lined up")
        .child(div().id("narrow").children(lines(Room::Narrow)))
        .child(
            div()
                .id("wide")
                .overflow_x_scroll()
                .child(div().w(px(WIDTH)).children(lines(Room::Wide))),
        )
}

fn row(name: &str, count: usize, note: Option<&'static str>, is_being_started: bool) -> QueueRow {
    QueueRow {
        id: name.to_owned(),
        file: name.to_owned(),
        name: name.to_owned(),
        folder: "brackets".to_owned(),
        picture: None,
        count,
        time: "3 h 45 min".to_owned(),
        time_each: (count > 1).then(|| "1 h 15 min".to_owned()),
        filament: "37.2 g".to_owned(),
        ends: "≈ 18:35".to_owned(),
        note,
        by: (count > 1 || is_being_started).then(|| "2 by ann, 1 by bob".to_owned()),
        is_being_started,
        in_short: format!("×{count} · 3 h 45 min · done ≈ 18:35 · 37.2 g"),
        in_words: name.to_owned(),
    }
}
