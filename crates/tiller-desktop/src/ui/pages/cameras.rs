mod adding;
mod eyes;
mod first;
mod full;
mod knobs;
mod live;
mod setup;
mod snapshot;
mod tile;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{CamerasBlank, OfferedCamera};

#[cfg(not(test))]
use self::tile::Tile;
use self::{adding::Adding, eyes::Eyes, tile::Hangs};
pub use self::{
    adding::offer_line, first::FirstCamera, knobs::Knobs, setup::OneCamera, tile::face_of,
};
#[cfg(test)]
pub use self::{live::LivePicture, tile::Tile};
use super::dashboard::follow_what_there_is;
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        navigation::Navigation,
        overlays::Overlays,
        parts::{button::Button, empty::Empty, icon::Icon, kept::Kept},
    },
};

const GAP: f32 = 20.0;
const NARROWEST_TILE: f32 = 380.0;
const PAGE_PADDING: f32 = 24.0;

pub struct Cameras {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    eyes: Entity<Eyes>,
    uids: Vec<String>,
    tiles: Vec<Kept<Tile>>,
    blank: Watch<Option<CamerasBlank>>,
    can_be_added: Watch<bool>,
    adding: Kept<Adding>,
}

impl Cameras {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_cameras();

        let eyes = cx.new(|cx| Eyes::new(connection, window, cx));
        let adding = cx.new(|cx| Adding::new(controls, cx));

        cx.observe(&eyes, |page, _, cx| page.follow_the_cameras(cx))
            .detach();

        let mut page = Self {
            blank: Watch::new(connection, Feed::Printer, cx, CamerasBlank::of),
            can_be_added: Watch::new(connection, Feed::Printer, cx, OfferedCamera::can_be_added),
            connection: connection.clone(),
            desk: desk.clone(),
            overlays: controls.overlays.clone(),
            eyes,
            uids: Vec::new(),
            tiles: Vec::new(),
            adding: Kept::new(adding, cx),
        };

        page.follow_the_cameras(cx);
        page
    }

    fn follow_the_cameras(&mut self, cx: &mut Context<Self>) {
        let uids: Vec<_> = self
            .eyes
            .read(cx)
            .cameras()
            .iter()
            .map(|camera| camera.uid.clone())
            .collect();

        if self.uids == uids {
            return;
        }

        follow_what_there_is(
            &mut self.tiles,
            &uids,
            |tile| &tile.uid,
            |uid, cx| {
                Tile::new(
                    &self.eyes,
                    &self.desk,
                    &self.overlays,
                    uid,
                    Hangs::AmongAll,
                    cx,
                )
            },
            cx,
        );
        self.uids = uids;
        cx.notify();
    }

    #[cfg(test)]
    pub fn tiles(&self) -> Vec<Entity<Tile>> {
        self.tiles.iter().map(|tile| tile.view().clone()).collect()
    }
}

fn nothing_to_show(connection: &Entity<Connection>, blank: &CamerasBlank) -> Empty {
    let connection = connection.clone();
    let again = Button::new("again", "Try again")
        .on_press(move |_, cx| connection.read(cx).read_cameras_again());

    Empty::new(Icon::Cameras, blank.title, blank.words.clone())
        .when(blank.can_try_again, |empty| empty.child(again))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn columns_in(window: &Window) -> u16 {
    let across = f32::from(window.viewport_size().width) - Navigation::width(window);
    let room = across.min(super::WIDEST) - 2.0 * PAGE_PADDING;

    ((room + GAP) / (NARROWEST_TILE + GAP)).max(1.0) as u16
}

impl Render for Cameras {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let blank = self.blank.get();
        let blank = blank
            .as_ref()
            .map(|blank| nothing_to_show(&self.connection, blank));

        let tiles = (!self.tiles.is_empty()).then(|| {
            div()
                .grid()
                .grid_cols(columns_in(window))
                .gap(px(GAP))
                .items_start()
                .children(
                    self.tiles
                        .iter()
                        .map(|tile| div().min_w_0().child(tile.show(window))),
                )
        });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(blank)
            .children(tiles)
            .when(*self.can_be_added.get(), |page| {
                page.child(self.adding.show(window))
            })
    }
}
