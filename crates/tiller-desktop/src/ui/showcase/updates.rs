use gpui::{div, prelude::*};
use tiller_client::{ShownRun, UpdateRow, UpdatesHead};

use crate::ui::{
    pages::{run_shown, update_line},
    parts::{button::Button, card::Card},
    skin::Skin,
};

const OPEN: &str = "klipper";

pub fn updates(skin: Skin) -> Card {
    let runs = ShownRun::examples()
        .into_iter()
        .map(|run| run_shown(&run, skin));

    let programs = UpdateRow::examples()
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let first = Button::new("first", row.first.label.clone()).on_press(|_, _| {});
            let others: Vec<_> = row
                .others
                .iter()
                .map(|deed| Button::new(deed.label.clone(), deed.label.clone()))
                .collect();

            div().id(("program", index)).child(update_line(
                &row,
                first,
                others,
                row.name == OPEN,
                |_, _| {},
                skin,
            ))
        });

    Card::new(UpdatesHead::TITLE)
        .children(runs)
        .children(programs)
}
