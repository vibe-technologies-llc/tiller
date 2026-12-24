use gpui::{Context, Entity, IntoElement, Render, Window, prelude::*};

use super::{
    eyes::Eyes,
    tile::{Hangs, Tile},
};
use crate::{
    desk::Desk,
    ui::{controls::Controls, overlays::Overlays},
};

pub struct FirstCamera {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    tile: Option<Entity<Tile>>,
    _eyes: Entity<Eyes>,
}

impl FirstCamera {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        controls.connection.read(cx).read_cameras();

        let eyes = cx.new(|cx| Eyes::new(&controls.connection, window, cx));

        cx.observe(&eyes, |card, eyes, cx| card.follow_the_first(&eyes, cx))
            .detach();

        let mut card = Self {
            desk: desk.clone(),
            overlays: controls.overlays.clone(),
            tile: None,
            _eyes: eyes.clone(),
        };

        card.follow_the_first(&eyes, cx);
        card
    }

    #[cfg(test)]
    pub fn tile(&self) -> Option<&Entity<Tile>> {
        self.tile.as_ref()
    }

    fn follow_the_first(&mut self, eyes: &Entity<Eyes>, cx: &mut Context<Self>) {
        let first = eyes.read(cx).first().map(|camera| camera.uid.clone());

        if self.tile.as_ref().map(|tile| &tile.read(cx).uid) == first.as_ref() {
            return;
        }

        self.tile = first.map(|uid| {
            let (desk, overlays) = (&self.desk, &self.overlays);

            let tile = cx.new(|cx| Tile::new(eyes, desk, overlays, uid, Hangs::OnTheDashboard, cx));

            cx.observe(&tile, |_, _, cx| cx.notify()).detach();
            tile
        });
        cx.notify();
    }
}

impl Render for FirstCamera {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.tile {
            Some(tile) => tile.clone().into_any_element(),
            None => gpui::Empty.into_any_element(),
        }
    }
}
