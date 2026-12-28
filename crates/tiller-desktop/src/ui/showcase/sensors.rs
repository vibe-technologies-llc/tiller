use gpui::{Role, div, prelude::*};
use tiller_client::{DashboardCard, FilamentSensor, SensorRow};

use super::REFUSED;
use crate::ui::{
    pages::{filament_line, sensor_line},
    parts::{card::Card, switch::Switch},
    skin::Skin,
};

pub fn sensors(skin: Skin) -> Card {
    let rows = SensorRow::examples();
    let lines = rows
        .iter()
        .enumerate()
        .map(|(index, row)| sensor_line(index, row, skin));
    let filaments = FilamentSensor::examples().into_iter().map(|sensor| {
        let refused = (!sensor.is_enabled).then_some(REFUSED);
        let switch = Switch::new(
            sensor.object.clone(),
            sensor.name.clone(),
            sensor.is_enabled,
            |_, _, _| {},
        )
        .named_beside()
        .refused(refused)
        .into_any_element();

        filament_line(&sensor, false, switch, skin)
    });

    Card::new(DashboardCard::Temperatures.title())
        .children(lines)
        .child(
            div()
                .id("filament-sensors")
                .role(Role::List)
                .aria_label(FilamentSensor::TITLE)
                .w_full()
                .flex()
                .flex_col()
                .children(filaments),
        )
}
