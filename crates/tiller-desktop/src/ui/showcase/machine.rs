use gpui::{div, prelude::*, px};
use tiller_client::{Endstops, Load, MachineNote, PowerRow, ServiceRow};

use super::REFUSED;
use crate::ui::{
    pages::{curves, endstop_list, note_line, power_line, service_line},
    parts::{button::Button, card::Card},
    skin::Skin,
};

pub fn machine(skin: Skin) -> Card {
    let notes = MachineNote::examples();
    let notes = notes.iter().map(|note| note_line(note, skin));

    let services = ServiceRow::examples()
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let deeds = [
                Button::new("restart", "Restart").on_press(|_, _| {}),
                Button::new("stop", "Stop").refused(Some(REFUSED)),
            ];

            div()
                .id(("service", index))
                .child(service_line(&row, deeds, skin))
        });

    let devices = PowerRow::examples()
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let refused = row.about.contains("locked").then(|| REFUSED.into());

            div()
                .id(("device", index))
                .child(power_line(&row, false, refused, |_, _, _| {}, skin))
        });

    Card::new("The machine")
        .children(notes)
        .child(curves(&Load::example(), skin))
        .child(rows().children(services))
        .child(rows().children(devices))
        .child(endstop_list(&Endstops::example(), skin))
}

fn rows() -> gpui::Div {
    div().flex().flex_col().gap(px(12.0))
}
