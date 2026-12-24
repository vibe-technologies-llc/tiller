use gpui::{Context, Entity, IntoElement, Window, div, prelude::*, px};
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

pub fn cameras(knobs: &Entity<Knobs>, skin: Skin) -> impl IntoElement {
    let faces = ShownCamera::examples()
        .into_iter()
        .map(|camera| Card::new(camera.name.clone()).child(face_of(&camera, skin)));
    let offered = OfferedCamera::test_picture();
    let deed = Button::new("put on", offered.action.label());

    div()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .children(faces)
        .child(Card::new(OfferedCamera::TITLE).child(offer_line(&offered, deed, skin)))
        .child(Card::new("Settings of a camera").child(knobs.clone()))
}
