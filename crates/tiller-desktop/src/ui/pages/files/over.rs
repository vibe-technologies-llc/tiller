use gpui::{
    Context, Entity, ExternalPaths, IntoElement, Render, StyleRefinement, Subscription, Window,
    div, prelude::*, px,
};
use tiller_client::{Icon, Topic, Uploads};

use super::{Place, sending::Sending};
use crate::{
    connection::{Connection, Heard},
    ui::{parts::icon::Glyph, skin::Skin},
};

const MARGIN: f32 = 24.0;

pub struct Over {
    connection: Entity<Connection>,
    place: Entity<Place>,
    sending: Entity<Sending>,
    takes_files: bool,
    _following: [Subscription; 3],
}

impl Over {
    pub fn new(
        connection: &Entity<Connection>,
        place: &Entity<Place>,
        sending: &Entity<Sending>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _following: [
                cx.subscribe(connection, |_, _, Heard(changes), cx| {
                    if changes.is_about(Topic::Files) || changes.is_about(Topic::Phase) {
                        cx.notify();
                    }
                }),
                cx.observe(place, |_, _, cx| cx.notify()),
                cx.observe(sending, |_, _, cx| cx.notify()),
            ],
            connection: connection.clone(),
            place: place.clone(),
            sending: sending.clone(),
            takes_files: true,
        }
    }

    pub fn take_files(&mut self, takes_files: bool, cx: &mut Context<Self>) {
        self.takes_files = takes_files;
        cx.notify();
    }

    fn drop_place(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let skin = Skin::of(cx);
        let open = self.place.read(cx).open.clone();
        let (invitation, is_refused) = self.connection.read(cx).read(|session| {
            (
                Uploads::invitation(session, &open),
                session.refuses_files_in(&open).is_some(),
            )
        });

        let ink = if is_refused { skin.muted } else { skin.accent };
        let sending = self.sending.clone();

        div()
            .id("drop-place")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .border_2()
            .border_dashed()
            .border_color(ink)
            .bg(skin.backdrop())
            .text_size(px(18.0))
            .text_color(ink)
            .opacity(0.0)
            .drag_over(|style: StyleRefinement, _: &ExternalPaths, _, _| style.opacity(1.0))
            .on_drop(move |dropped: &ExternalPaths, _, cx| {
                if !is_refused {
                    sending.update(cx, |_, cx| {
                        Sending::take(open.clone(), dropped.paths().to_vec(), cx);
                    });
                }
            })
            .child(Glyph::new(Icon::Upload).size(px(32.0)).colour(ink))
            .child(invitation)
    }
}

impl Render for Over {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .absolute()
                    .left(px(MARGIN))
                    .bottom(px(MARGIN / 2.0))
                    .child(self.sending.clone()),
            )
            .when(self.takes_files, |over| over.child(self.drop_place(cx)))
    }
}
