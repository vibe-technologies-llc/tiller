mod computer;
mod devices;
mod endstops;
mod load;
mod logs;
mod notes;
mod power;
mod services;
mod updates;

use gpui::{Context, Div, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{MachineDeed, SetupHead, Topic};

use self::{
    computer::{ComputerCard, Versions},
    devices::DevicesCard,
    endstops::EndstopsCard,
    load::LoadCard,
    logs::LogsCard,
    notes::Notes,
    power::PowerCard,
    services::ServicesCard,
    updates::UpdatesCard,
};
pub use self::{
    endstops::endstop_list,
    load::curves,
    notes::note_line,
    power::power_line,
    services::service_line,
    updates::{run_shown, update_line},
};
use super::{
    files::{FilesDesk, Over},
    state_line,
};
use crate::{
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            kept::Kept,
        },
        skin::Skin,
    },
};

const GAP: f32 = 20.0;
const TWO_COLUMNS_FROM: f32 = 1100.0;

pub struct Machine {
    desk: Entity<Desk>,
    is_offered: Watch<bool>,
    head: Watch<Option<SetupHead>>,
    notes: Kept<Notes>,
    load: Kept<LoadCard>,
    computer: Kept<ComputerCard>,
    versions: Kept<Versions>,
    power: Kept<PowerCard>,
    services: Kept<ServicesCard>,
    updates: Kept<UpdatesCard>,
    endstops: Kept<EndstopsCard>,
    logs: Kept<LogsCard>,
    devices: Kept<DevicesCard>,
    over: Entity<Over>,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardsDrawn {
    pub page: usize,
    pub load: usize,
    pub computer: usize,
    pub services: usize,
    pub power: usize,
    pub updates: usize,
}

struct Buttons<K>(Vec<(K, Entity<ActionButton>)>);

impl<K> Default for Buttons<K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Clone + PartialEq> Buttons<K> {
    fn follow<V: 'static>(
        &mut self,
        wanted: impl IntoIterator<Item = K>,
        make: impl Fn(&K, &mut Context<ActionButton>) -> ActionButton,
        cx: &mut Context<V>,
    ) {
        let mut kept = std::mem::take(&mut self.0);

        self.0 = wanted
            .into_iter()
            .map(|known_by| {
                if let Some(index) = kept.iter().position(|(one, _)| *one == known_by) {
                    return kept.swap_remove(index);
                }

                let button = cx.new(|cx| make(&known_by, cx));

                (known_by, button)
            })
            .collect();
    }

    fn shown(&self) -> impl Iterator<Item = Entity<ActionButton>> {
        self.0.iter().map(|(_, button)| button.clone())
    }
}

fn with_a_short_name(
    controls: &Controls,
    deed: &MachineDeed,
    cx: &mut Context<ActionButton>,
) -> ActionButton {
    ActionButton::new(controls.clone(), deed.clone().action(), Look::Plain, cx)
        .named(deed.short_label(), deed.label())
}

fn with_room_below(card: Option<Card>) -> Div {
    div()
        .w_full()
        .children(card.map(|card| div().pb(px(GAP)).child(card)))
}

fn quiet(words: impl IntoElement, skin: Skin) -> Div {
    div()
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(words)
}

fn heading(name: String, about: &str, skin: Skin) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .child(name)
        .when(!about.is_empty(), |heading| {
            heading.child(quiet(about.to_owned(), skin))
        })
}

impl Machine {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        files: &FilesDesk,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_setup();
        connection.read(cx).read_computer();
        connection.read(cx).read_updates();

        let notes = cx.new(|cx| Notes::new(connection, cx));
        let load = cx.new(|cx| LoadCard::new(connection, cx));
        let computer = cx.new(|cx| ComputerCard::new(controls.clone(), cx));
        let versions = cx.new(|cx| Versions::new(connection, cx));
        let power = cx.new(|cx| PowerCard::new(controls.clone(), cx));
        let services = cx.new(|cx| ServicesCard::new(controls.clone(), cx));
        let updates = cx.new(|cx| UpdatesCard::new(controls.clone(), cx));
        let endstops = cx.new(|cx| EndstopsCard::new(controls, cx));
        let logs = cx.new(|cx| LogsCard::new(controls, desk, files, cx));
        let devices = cx.new(|cx| DevicesCard::new(controls.clone(), cx));

        Self {
            desk: desk.clone(),
            is_offered: Watch::new(connection, Feed::Printer, cx, SetupHead::is_offered),
            head: Watch::new(connection, Feed::Topic(Topic::Setup), cx, SetupHead::of),
            notes: Kept::new(notes, cx),
            load: Kept::new(load, cx),
            computer: Kept::new(computer, cx),
            versions: Kept::new(versions, cx),
            power: Kept::new(power, cx),
            services: Kept::new(services, cx),
            updates: Kept::new(updates, cx),
            endstops: Kept::new(endstops, cx),
            logs: Kept::new(logs, cx),
            devices: Kept::new(devices, cx),
            over: files.over_another_page(connection, cx),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn over(&self) -> &Entity<Over> {
        &self.over
    }

    #[cfg(test)]
    pub fn draws(&self, cx: &gpui::App) -> CardsDrawn {
        CardsDrawn {
            page: self.times_drawn,
            load: self.load.view().read(cx).times_drawn,
            computer: self.computer.view().read(cx).times_drawn,
            services: self.services.view().read(cx).times_drawn,
            power: self.power.view().read(cx).times_drawn,
            updates: self.updates.view().read(cx).rows_drawn(cx),
        }
    }

    fn setting_up(&self, skin: Skin) -> Card {
        let desk = self.desk.clone();
        let state = self
            .head
            .get()
            .as_ref()
            .map(|head| state_line(head.headline, head.tone, skin));

        Card::new(SetupHead::TITLE)
            .child(SetupHead::ABOUT)
            .children(state)
            .child(
                div().flex().child(
                    Button::new("set-up", SetupHead::OPEN)
                        .look(Look::Primary)
                        .on_press(move |_, cx| desk.update(cx, Desk::open_the_setup)),
                ),
            )
    }
}

impl Render for Machine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let setting_up = self.is_offered.get().then(|| self.setting_up(Skin::of(cx)));

        let column = || div().flex().flex_col().min_w_0();
        let the_computer = column()
            .child(self.power.show(window))
            .child(self.load.show(window))
            .child(self.computer.show(window))
            .child(self.versions.show(window));
        let what_it_runs = column()
            .child(with_room_below(setting_up))
            .child(self.services.show(window))
            .child(self.updates.show(window))
            .child(self.endstops.show(window))
            .child(self.logs.show(window))
            .child(self.devices.show(window));

        column()
            .child(self.notes.show(window))
            .child(div().flex().gap_x(px(GAP)).map(|page| {
                if is_wide {
                    page.items_start()
                        .child(the_computer.flex_1())
                        .child(what_it_runs.flex_1())
                } else {
                    page.flex_col()
                        .child(the_computer.w_full())
                        .child(what_it_runs.w_full())
                }
            }))
    }
}
