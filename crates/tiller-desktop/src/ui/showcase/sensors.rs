use gpui::prelude::*;
use tiller_client::{DashboardCard, SensorRow};

use crate::ui::{pages::sensor_line, parts::card::Card, skin::Skin};

pub fn sensors(skin: Skin) -> Card {
    let rows = SensorRow::examples();
    let lines = rows
        .iter()
        .enumerate()
        .map(|(index, row)| sensor_line(index, row, skin));

    Card::new(DashboardCard::Temperatures.title()).children(lines)
}
