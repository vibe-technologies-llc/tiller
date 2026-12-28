use gpui::{App, Entity, WeakEntity, Window};
use tiller_client::OverviewRow;

use crate::{
    connection::Connection,
    desk::Desk,
    preferences::StopPress,
    ui::{
        asking::{Asked, ask_above},
        overlays::Overlays,
    },
};

pub struct StopButton {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    asked: Option<WeakEntity<Asked>>,
}

impl StopButton {
    pub fn new(desk: Entity<Desk>, overlays: Entity<Overlays>) -> Self {
        Self {
            desk,
            overlays,
            asked: None,
        }
    }

    pub fn press(
        &mut self,
        connection: &Entity<Connection>,
        name: Option<&str>,
        is_refused: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if is_refused || self.desk.read(cx).stop_press() == StopPress::OneClick {
            stop(connection, cx);
            return;
        }

        if self.asked.as_ref().and_then(WeakEntity::upgrade).is_some() {
            return;
        }

        let connection = connection.clone();

        self.asked = Some(ask_above(
            OverviewRow::stop_question(name),
            &self.overlays,
            move |is_agreed, _, cx| {
                if is_agreed {
                    stop(&connection, cx);
                }
            },
            window,
            cx,
        ));
    }
}

fn stop(connection: &Entity<Connection>, cx: &mut App) {
    connection.update(cx, |connection, cx| {
        connection.emergency_stop(cx);
    });
}
