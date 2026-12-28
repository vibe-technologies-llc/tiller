use gpui::{SharedString, prelude::*};
use tiller_client::{Arranging, CardRow, PartList};

use crate::ui::{
    pages::{arranged_card, part_line},
    parts::{
        button::{Button, Look},
        card::Card,
    },
    skin::Skin,
};

pub fn arranged_cards(skin: Skin) -> Card {
    let rows = CardRow::examples()
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            gpui::div()
                .id(("arranged", index))
                .child(arranged_card(&row, |_, _, _| {}, skin))
        });

    Card::new(SharedString::from(Arranging::TITLE)).children(rows)
}

pub fn parts_of_a_plate(skin: Skin) -> Card {
    let lists = PartList::examples()
        .into_iter()
        .enumerate()
        .map(|(number, list)| {
            let summary = Button::new(("parts", number), list.summary.clone())
                .look(Look::Bare)
                .expanded(true)
                .on_press(|_, _| {});
            let rows = list.rows.iter().map(|row| {
                let leave_out = (!row.is_left_out).then(|| {
                    Button::new("leave-out", row.leave_out.label())
                        .spoken(Some(row.spoken.clone().into()))
                        .look(Look::Bare)
                        .on_press(|_, _| {})
                        .into_any_element()
                });

                part_line(row, leave_out, skin)
            });

            gpui::div()
                .flex()
                .flex_col()
                .gap(gpui::px(4.0))
                .child(gpui::div().flex().child(summary))
                .children(rows)
        });

    Card::new(SharedString::from("Parts of a plate")).children(lists)
}
