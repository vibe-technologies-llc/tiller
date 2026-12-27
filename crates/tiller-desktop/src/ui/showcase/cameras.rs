use gpui::{Context, Entity, Window, prelude::*};
use tiller_client::{CameraSetting, OfferedCamera, ShownCamera};

use super::Showcase;
use crate::ui::{
    pages::{Knobs, face_of, offer_line},
    parts::{button::Button, card::Card},
    skin::Skin,
};

pub fn knobs(window: &mut Window, cx: &mut Context<Showcase>) -> Entity<Knobs> {
    cx.new(|cx| {
        let mut knobs = Knobs::new(|_, _| None);

        knobs.show(&CameraSetting::examples(), window, cx);
        knobs
    })
}

pub fn cameras(knobs: &Entity<Knobs>, skin: Skin) -> Vec<Card> {
    let faces = ShownCamera::examples()
        .into_iter()
        .map(|camera| Card::new(camera.name.clone()).child(face_of(&camera, skin)));
    let offered = OfferedCamera::test_picture();
    let deed = Button::new("put on", offered.action.label());

    faces
        .chain([
            Card::new(OfferedCamera::TITLE).child(offer_line(&offered, deed, skin)),
            Card::new("Settings of a camera").child(knobs.clone()),
        ])
        .collect()
}
