use gpui::{
    AnyElement, Context, Entity, IntoElement, Pixels, Render, Role, Window, div, prelude::*, px,
};
use tiller_client::{CameraSetup, CameraStand, Page, ShownCamera};

use super::{
    eyes::Eyes,
    full::open_in_full,
    live::{LivePicture, Reshaped, picture_frame, words_over},
    snapshot::Snapshot,
};
use crate::{
    desk::Desk,
    ui::{
        overlays::Overlays,
        pages::state_line,
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
        },
        skin::Skin,
    },
};

const SHARE_OF_THE_WINDOW: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hangs {
    AmongAll,
    OnTheDashboard,
}

pub struct Tile {
    eyes: Entity<Eyes>,
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    pub uid: String,
    hangs: Hangs,
    camera: Option<ShownCamera>,
    pub picture: Entity<LivePicture>,
    snapshot: Entity<Snapshot>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl Tile {
    pub fn new(
        eyes: &Entity<Eyes>,
        desk: &Entity<Desk>,
        overlays: &Entity<Overlays>,
        uid: String,
        hangs: Hangs,
        cx: &mut Context<Self>,
    ) -> Self {
        let picture = cx.new(|cx| LivePicture::new(eyes, &uid, share_of_the_window, cx));
        let snapshot = cx.new(|cx| Snapshot::new(eyes, &uid, cx));

        cx.observe(eyes, |tile, eyes, cx| {
            let camera = eyes.read(cx).camera(&tile.uid).cloned();

            if tile.camera != camera {
                tile.camera = camera;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&picture, |_, _, Reshaped, cx| cx.notify())
            .detach();
        cx.observe(&snapshot, |_, _, cx| cx.notify()).detach();

        Self {
            camera: eyes.read(cx).camera(&uid).cloned(),
            eyes: eyes.clone(),
            desk: desk.clone(),
            overlays: overlays.clone(),
            uid,
            hangs,
            picture,
            snapshot,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn all_cameras(&self) -> Button {
        let desk = self.desk.clone();

        Button::new("all cameras", CameraSetup::BACK)
            .look(Look::Bare)
            .on_press(move |_, cx| desk.update(cx, |desk, cx| desk.open_page(Page::Cameras, cx)))
    }

    fn full_size(&self, camera: &ShownCamera) -> Button {
        let (eyes, overlays) = (self.eyes.clone(), self.overlays.clone());
        let uid = self.uid.clone();

        Button::new("full size", ShownCamera::FULL_SIZE)
            .spoken(Some(camera.spoken(ShownCamera::FULL_SIZE).into()))
            .icon(Icon::Maximise)
            .on_press(move |window, cx| open_in_full(&eyes, &overlays, &uid, window, cx))
    }

    fn settings(&self, camera: &ShownCamera) -> Button {
        let (desk, uid) = (self.desk.clone(), self.uid.clone());

        Button::new("settings", ShownCamera::SETTINGS)
            .spoken(Some(camera.settings_in_words().into()))
            .icon(Icon::Settings)
            .look(Look::Bare)
            .on_press(move |_, cx| desk.update(cx, |desk, cx| desk.open_a_camera(&uid, cx)))
    }
}

pub fn share_of_the_window(window: &Window) -> Pixels {
    window.viewport_size().height * SHARE_OF_THE_WINDOW
}

pub fn standing(camera: &ShownCamera, skin: Skin) -> impl IntoElement + use<> {
    let trouble = camera.trouble.clone().map(|trouble| {
        let selector = trouble.clone();

        div()
            .id("trouble")
            .debug_selector(|| selector)
            .role(Role::Status)
            .aria_label(trouble.clone())
            .text_color(skin.warning)
            .child(trouble)
    });

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(state_line(camera.state.clone(), camera.tone, skin))
        .children(trouble)
}

pub fn buttons(buttons: impl IntoIterator<Item = AnyElement>) -> impl IntoElement {
    div().flex().flex_wrap().gap(px(8.0)).children(buttons)
}

pub fn face_of(camera: &ShownCamera, skin: Skin) -> impl IntoElement + use<> {
    let room = camera.turn.room_for(camera.shape);
    let words = camera.says(CameraStand::default(), false);

    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(picture_frame(
            camera.in_words(),
            f64::from(room.width) / f64::from(room.height),
            px(200.0),
            [words_over(camera, words, skin)],
            skin,
        ))
        .child(standing(camera, skin))
}

impl Render for Tile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let Some(camera) = &self.camera else {
            return gpui::Empty.into_any_element();
        };

        let full_size = camera
            .shows_something()
            .then(|| self.full_size(camera).into_any_element());
        let snapshot = camera
            .snapshot
            .is_some()
            .then(|| self.snapshot.clone().into_any_element());
        let settings = camera
            .is_ours
            .then(|| self.settings(camera).into_any_element());

        let deeds: Vec<_> = [full_size, snapshot, settings]
            .into_iter()
            .flatten()
            .collect();

        Card::new(camera.name.clone())
            .when(self.hangs == Hangs::OnTheDashboard, |card| {
                card.tool(self.all_cameras())
            })
            .child(self.picture.clone())
            .child(standing(camera, skin))
            .when(!deeds.is_empty(), |card| card.child(buttons(deeds)))
            .into_any_element()
    }
}
