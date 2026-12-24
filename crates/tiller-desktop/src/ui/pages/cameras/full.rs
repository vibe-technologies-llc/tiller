use gpui::{
    App, Context, Entity, FocusHandle, IntoElement, Pixels, Render, Window, div, prelude::*, px,
};

use super::{
    eyes::Eyes,
    live::{LivePicture, Reshaped},
    snapshot::Snapshot,
    tile::{buttons, standing},
};
use crate::ui::{
    overlays::Overlays,
    parts::button::{Button, Look},
    skin::Skin,
};

const AROUND_THE_PICTURE: f32 = 290.0;
const LOWEST: f32 = 120.0;

pub struct InFull {
    eyes: Entity<Eyes>,
    overlays: Entity<Overlays>,
    uid: String,
    picture: Entity<LivePicture>,
    snapshot: Entity<Snapshot>,
    close: FocusHandle,
}

pub fn open_in_full(
    eyes: &Entity<Eyes>,
    overlays: &Entity<Overlays>,
    uid: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(name) = eyes.read(cx).camera(uid).map(|camera| camera.name.clone()) else {
        return;
    };

    let full = cx.new(|cx| InFull::new(eyes, overlays, uid, window, cx));
    let close = full.read(cx).close.clone();

    overlays.update(cx, |overlays, cx| {
        overlays.open_wide(name, full, &close, window, cx);
    });
}

impl InFull {
    fn new(
        eyes: &Entity<Eyes>,
        overlays: &Entity<Overlays>,
        uid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shown_by = cx.entity_id();

        eyes.update(cx, |eyes, cx| eyes.show_in_full(uid, shown_by, cx));
        cx.on_release(move |full, cx| {
            full.eyes
                .update(cx, |eyes, cx| eyes.no_longer_in_full(shown_by, cx));
        })
        .detach();

        let picture = cx.new(|cx| LivePicture::new(eyes, uid, below_the_header, cx).in_full());

        cx.observe_in(eyes, window, |full, eyes, window, cx| {
            if eyes.read(cx).camera(&full.uid).is_none() {
                full.close(window, cx);
            }

            cx.notify();
        })
        .detach();
        cx.subscribe(&picture, |_, _, Reshaped, cx| cx.notify())
            .detach();

        Self {
            eyes: eyes.clone(),
            overlays: overlays.clone(),
            uid: uid.to_owned(),
            picture,
            snapshot: cx.new(|cx| Snapshot::new(eyes, uid, cx)),
            close: cx.focus_handle().tab_stop(true),
        }
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
    }
}

fn below_the_header(window: &Window) -> Pixels {
    (window.viewport_size().height - px(AROUND_THE_PICTURE)).max(px(LOWEST))
}

impl Render for InFull {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let full = cx.weak_entity();
        let camera = self.eyes.read(cx).camera(&self.uid);

        let close = Button::new("close", "Close")
            .look(Look::Primary)
            .focus(&self.close)
            .on_press(move |window, cx| {
                let _it_may_be_gone = full.update(cx, |full, cx| full.close(window, cx));
            });

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.picture.clone())
            .children(camera.map(|camera| standing(camera, skin)))
            .child(div().flex().justify_end().child(buttons([
                self.snapshot.clone().into_any_element(),
                close.into_any_element(),
            ])))
    }
}
