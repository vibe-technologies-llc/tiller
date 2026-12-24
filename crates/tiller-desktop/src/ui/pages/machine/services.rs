use gpui::{Context, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{MachineDeed, ServiceRow};

use super::{Buttons, heading, quiet, with_a_short_name, with_room_below};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        pages::{dashboard::follow_what_there_is, state_line},
        parts::{card::Card, kept::Kept},
        skin::Skin,
    },
};

pub struct ServicesCard {
    controls: Controls,
    names: Watch<Option<Vec<String>>>,
    rows: Vec<Kept<Service>>,
    #[cfg(test)]
    pub times_drawn: usize,
}

pub struct Service {
    controls: Controls,
    name: String,
    row: Watch<Option<ServiceRow>>,
    buttons: Buttons<MachineDeed>,
}

impl ServicesCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        Self {
            names: Watch::new(&controls.connection, Feed::Printer, cx, |session| {
                ServiceRow::all(session).map(|rows| rows.into_iter().map(|row| row.name).collect())
            }),
            rows: Vec::new(),
            controls,
            #[cfg(test)]
            times_drawn: 0,
        }
    }
}

impl Service {
    fn new(controls: &Controls, name: String, cx: &mut Context<Self>) -> Self {
        let wanted = name.clone();

        Self {
            row: Watch::new(&controls.connection, Feed::Printer, cx, move |session| {
                ServiceRow::all(session)?
                    .into_iter()
                    .find(|row| row.name == wanted)
            }),
            controls: controls.clone(),
            name,
            buttons: Buttons::default(),
        }
    }
}

pub fn service_line(
    row: &ServiceRow,
    deeds: impl IntoIterator<Item = impl IntoElement>,
    skin: Skin,
) -> impl IntoElement {
    let spoken = format!("{}: {}", row.name, row.headline);
    let selector = spoken.clone();

    div()
        .id("service")
        .debug_selector(|| selector)
        .role(Role::Group)
        .aria_label(spoken)
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.0))
        .gap_y(px(4.0))
        .child(heading(row.name.clone(), row.about, skin).min_w(px(140.0)))
        .child(state_line(row.headline, row.tone, skin))
        .child(div().flex().justify_end().gap(px(8.0)).children(deeds))
}

impl Render for ServicesCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let names = self.names.get().clone();

        follow_what_there_is(
            &mut self.rows,
            names.as_deref().unwrap_or_default(),
            |row| &row.name,
            |name, cx| Service::new(&self.controls, name, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let rows = self.rows.iter().map(|row| row.show(window));

        with_room_below(names.map(|names| {
            Card::new(ServiceRow::TITLE)
                .when(names.is_empty(), |card| {
                    card.child(quiet(ServiceRow::NONE, skin))
                })
                .children(rows)
        }))
    }
}

impl Render for Service {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let deeds = self
            .row
            .get()
            .as_ref()
            .map_or_else(Vec::new, |row| row.deeds.clone());

        self.buttons.follow(
            deeds,
            |deed, cx| with_a_short_name(&self.controls, deed, cx),
            cx,
        );

        let skin = Skin::of(cx);

        div().w_full().children(
            self.row
                .get()
                .as_ref()
                .map(|row| service_line(row, self.buttons.shown(), skin)),
        )
    }
}
