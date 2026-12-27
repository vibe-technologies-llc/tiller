use gpui::{Context, Entity, FocusHandle, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::Tone;

use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        frame::holds_the_window,
        parts::{menu::Menu, tooltip::Tooltip},
        skin::Skin,
    },
};

pub struct PrinterFace {
    printers: Entity<Menu>,
    connection: Entity<Connection>,
    state: Watch<(Tone, &'static str)>,
    pub focus: FocusHandle,
}

impl PrinterFace {
    pub fn new(
        connection: &Entity<Connection>,
        printers: Entity<Menu>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(connection, |_, _, cx| cx.notify()).detach();

        Self {
            printers,
            state: Watch::new(connection, Feed::Printer, cx, |session| {
                let summary = session.summary();

                (summary.tone, summary.headline)
            }),
            connection: connection.clone(),
            focus: cx.focus_handle(),
        }
    }

    fn place(&self, skin: Skin, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let connection = self.connection.read(cx);
        let place = connection.place().filter(|_| connection.leads_outside())?;

        Some(
            div()
                .id("place")
                .debug_selector(|| place.label().to_owned())
                .role(Role::Status)
                .aria_label(place.label())
                .flex_none()
                .tooltip(Tooltip::build(place.sentence(), None))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(skin.muted)
                .child(place.label()),
        )
    }
}

impl Render for PrinterFace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let (tone, words) = *self.state.get();

        let name = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(4.0))
            .child(div().min_w_0().child(self.printers.clone()))
            .children(self.place(skin, cx));
        let state = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(8.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(skin.muted)
            .child(
                div()
                    .flex_none()
                    .size(px(8.0))
                    .rounded_full()
                    .bg(skin.tone(tone)),
            )
            .child(
                div()
                    .id("state")
                    .role(Role::Status)
                    .aria_label(words)
                    .min_w_0()
                    .truncate()
                    .child(words),
            );

        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(name)
            .child(holds_the_window(state, window))
    }
}
