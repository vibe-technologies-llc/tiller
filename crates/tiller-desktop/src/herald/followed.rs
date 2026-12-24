use std::time::Duration;

use gpui::{App, Context, Entity, Subscription};
use tiller_client::{Notice, OverviewRow, Tiding, Tidings};
use tiller_link::{Address, LinkError};

use super::Herald;
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Connection, Heard, Moved},
};

pub struct Followed {
    address: Address,
    heeded: Option<Heeded>,
    tidings: Tidings,
    since: Duration,
}

struct Heeded {
    connection: Entity<Connection>,
    _hearing: [Subscription; 3],
}

impl Followed {
    pub fn new(address: Address) -> Self {
        Self {
            address,
            heeded: None,
            tidings: Tidings::default(),
            since: since_the_epoch(),
        }
    }

    pub fn address(&self) -> &Address {
        &self.address
    }

    pub fn connection(&self) -> Option<&Entity<Connection>> {
        self.heeded.as_ref().map(|heeded| &heeded.connection)
    }

    pub fn move_to(
        &mut self,
        connection: Result<Entity<Connection>, LinkError>,
        cx: &mut Context<Herald>,
    ) -> Option<Tiding> {
        let connection = connection.ok();

        if self.connection() == connection.as_ref() {
            return None;
        }

        let last_news = self.look(since_the_epoch(), cx);

        self.heeded = connection.map(|connection| Heeded {
            _hearing: [
                cx.subscribe(&connection, |herald, connection, _: &Heard, cx| {
                    herald.heard_of(&connection, cx);
                }),
                cx.subscribe(&connection, |herald, connection, _: &Moved, cx| {
                    herald.heard_of(&connection, cx);
                }),
                cx.subscribe(&connection, |herald, connection, notice: &Notice, cx| {
                    herald.a_connection_complains(&connection, notice, cx);
                }),
            ],
            connection,
        });
        last_news
    }

    pub fn look(&mut self, now: Duration, cx: &App) -> Option<Tiding> {
        let connection = self.heeded.as_ref()?.connection.read(cx);

        connection.read(|session| self.tidings.look(session, now))
    }

    pub fn look_again_at(&self) -> Option<Duration> {
        self.tidings.look_again_at()
    }

    pub fn state(&self, cx: &App) -> Option<OverviewRow> {
        let connection = self.connection()?.read(cx);

        Some(connection.read(|session| OverviewRow::of(session, self.since, seconds_east)))
    }
}
