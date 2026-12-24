use gpui::{Context, Entity, EntityId, Window, WindowVisibility};
use tiller_client::{Onlooker, Phase, Session, ShownCamera, Topic};
use tiller_link::Address;

use crate::connection::{Connection, Heard, Moved};

pub struct Eyes {
    connection: Entity<Connection>,
    onlooker: Onlooker,
    seen: Seen,
    in_full: Option<(String, EntityId)>,
    is_window_seen: bool,
}

#[derive(Clone, PartialEq)]
struct Seen {
    cameras: Vec<ShownCamera>,
    is_live: bool,
    at: Address,
}

impl Eyes {
    pub fn new(
        connection: &Entity<Connection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(connection, |eyes, _, Heard(changes), cx| {
            if changes.is_about(Topic::Cameras) || changes.is_about(Topic::Phase) {
                eyes.look_again(cx);
            }
        })
        .detach();
        cx.subscribe(connection, |eyes, _, Moved, cx| {
            eyes.onlooker.try_every_video_again();
            eyes.look_again(cx);
        })
        .detach();
        cx.observe_window_visibility(window, |eyes, visibility: WindowVisibility, _, cx| {
            eyes.is_window_seen = visibility.is_visible();
            cx.notify();
        })
        .detach();

        let onlooker = Onlooker {
            host: host_of(connection.read(cx)),
            plays_video: true,
            plays_webrtc: true,
            ..Onlooker::default()
        };

        Self {
            seen: Seen::through(connection.read(cx), &onlooker),
            connection: connection.clone(),
            onlooker,
            in_full: None,
            is_window_seen: window.visibility().is_visible(),
        }
    }

    pub fn connection(&self) -> &Entity<Connection> {
        &self.connection
    }

    pub fn cameras(&self) -> &[ShownCamera] {
        &self.seen.cameras
    }

    pub fn first(&self) -> Option<&ShownCamera> {
        self.seen.cameras.iter().find(|camera| camera.is_on)
    }

    pub fn camera(&self, uid: &str) -> Option<&ShownCamera> {
        self.seen.cameras.iter().find(|camera| camera.uid == uid)
    }

    pub fn is_live(&self) -> bool {
        self.seen.is_live
    }

    pub fn looks_at(&self) -> &Address {
        &self.seen.at
    }

    pub fn may_look(&self, is_in_full: bool) -> bool {
        self.is_window_seen && (is_in_full || self.in_full.is_none())
    }

    pub fn give_up_the_video_of(
        &mut self,
        uid: &str,
        trouble: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.onlooker.give_up_the_video_of(uid, trouble);
        self.look_again(cx);
    }

    pub fn try_the_video_again(&mut self, uid: &str, cx: &mut Context<Self>) {
        self.onlooker.try_the_video_again(uid);
        self.look_again(cx);
    }

    pub fn show_in_full(&mut self, uid: &str, shown_by: EntityId, cx: &mut Context<Self>) {
        self.in_full = Some((uid.to_owned(), shown_by));
        cx.notify();
    }

    pub fn no_longer_in_full(&mut self, shown_by: EntityId, cx: &mut Context<Self>) {
        if self.in_full.take_if(|(_, by)| *by == shown_by).is_some() {
            cx.notify();
        }
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let connection = self.connection.read(cx);

        let is_back = connection.read(Session::phase) == Phase::Live && !self.seen.is_live;

        self.onlooker.host = host_of(connection);

        if is_back {
            self.onlooker.try_every_video_again();
        }

        let seen = Seen::through(connection, &self.onlooker);

        if self.seen != seen {
            self.seen = seen;
            cx.notify();
        }
    }
}

impl Seen {
    fn through(connection: &Connection, onlooker: &Onlooker) -> Self {
        let (at, _) = connection.is_answering_at();

        connection.read(|session| Self {
            cameras: ShownCamera::all(session, onlooker),
            is_live: session.phase() == Phase::Live,
            at: at.clone(),
        })
    }
}

fn host_of(connection: &Connection) -> String {
    let (address, _) = connection.is_answering_at();

    address.host().to_owned()
}
