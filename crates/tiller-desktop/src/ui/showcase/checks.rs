use std::collections::BTreeSet;

use gpui::{div, prelude::*, px};
use tiller_client::ShownCheck;

use crate::ui::{pages::check_shown, parts::card::Card, skin::Skin};

pub fn checks(skin: Skin) -> Card {
    let checks = ShownCheck::examples()
        .into_iter()
        .enumerate()
        .map(|(index, shown)| {
            div()
                .id(("check", index))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .children(check_shown(&shown, &BTreeSet::new(), |_, _| {}, skin))
        });

    Card::new(ShownCheck::TITLE).children(checks)
}
