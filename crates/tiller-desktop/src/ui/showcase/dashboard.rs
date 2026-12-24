use gpui::{SharedString, prelude::*};
use tiller_client::{Arranging, CardRow};

use crate::ui::{pages::arranged_card, parts::card::Card, skin::Skin};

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
