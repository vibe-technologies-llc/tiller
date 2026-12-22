use std::{
    mem,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_channel::{Receiver, Sender};
use parking_lot::Mutex;
use tiller_client::{Session, SessionError};
use tokio::sync::{Notify, watch};

use crate::{News, Standing};

pub struct Shared {
    state: Mutex<State>,
    outgoing: Notify,
    doubt: Notify,
    closing: watch::Sender<bool>,
    news: Sender<()>,
}

struct State {
    session: Session,
    standing: Standing,
    has_moved: bool,
}

impl Shared {
    pub fn new(session: Session) -> (Self, Receiver<()>) {
        let (news, woken) = async_channel::bounded(1);
        let state = State {
            session,
            standing: Standing::Connecting { after: None },
            has_moved: true,
        };

        let shared = Self {
            state: Mutex::new(state),
            outgoing: Notify::new(),
            doubt: Notify::new(),
            closing: watch::Sender::new(false),
            news,
        };

        shared.tell();
        (shared, woken)
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        look(&self.state.lock().session)
    }

    pub fn change<T>(&self, change: impl FnOnce(&mut Session, Duration) -> T) -> T {
        let changed = change(&mut self.state.lock().session, moment());

        self.outgoing.notify_one();
        self.tell();
        changed
    }

    pub fn standing(&self) -> Standing {
        self.state.lock().standing.clone()
    }

    pub fn connecting(&self) {
        let mut state = self.state.lock();

        let after = match mem::replace(&mut state.standing, Standing::Connected) {
            Standing::Waiting { problem, .. } => Some(problem),
            Standing::Connecting { after } => after,
            Standing::Connected | Standing::Closed => None,
        };

        state.stand(Standing::Connecting { after });
        drop(state);
        self.tell();
    }

    pub fn opened(&self) {
        let mut state = self.state.lock();

        state.session.opened(moment());
        state.stand(Standing::Connected);
        drop(state);
        self.tell();
    }

    pub fn ended(&self, standing: Standing) {
        let mut state = self.state.lock();

        state.session.closed();
        state.stand(standing);
        drop(state);
        self.tell();
    }

    pub fn received(&self, text: &str) -> Result<(), SessionError> {
        self.change(|session, now| session.received(now, text))
    }

    pub fn keep_time(&self) -> Option<Duration> {
        let (is_due, wait) = self.read(|session| {
            let now = moment();
            let due = session.next_tick();

            (
                due.is_some_and(|due| due <= now),
                due.map(|due| due.saturating_sub(now)),
            )
        });

        if !is_due {
            return wait;
        }

        self.change(|session, now| {
            session.tick(now);
            session.next_tick().map(|due| due.saturating_sub(now))
        })
    }

    pub fn next_frame(&self) -> Option<String> {
        self.state.lock().session.next_frame()
    }

    pub async fn something_to_write(&self) {
        self.outgoing.notified().await;
    }

    pub fn wake_the_writer(&self) {
        self.outgoing.notify_one();
    }

    pub fn doubt(&self) {
        self.doubt.notify_one();
    }

    pub async fn doubted(&self) {
        self.doubt.notified().await;
    }

    pub fn close(&self) {
        self.closing.send_replace(true);
    }

    pub fn is_closing(&self) -> bool {
        *self.closing.borrow()
    }

    pub async fn closing(&self) {
        let mut closing = self.closing.subscribe();
        let _the_sender_is_ours = closing.wait_for(|closing| *closing).await;
    }

    pub fn end_the_news(&self) {
        self.news.close();
    }

    pub fn take_news(&self) -> News {
        let mut state = self.state.lock();

        let has_moved = mem::take(&mut state.has_moved);

        News {
            standing: has_moved.then(|| state.standing.clone()),
            changes: state.session.take_changes(),
        }
    }

    fn tell(&self) {
        let _one_waiting_is_enough = self.news.try_send(());
    }
}

impl State {
    fn stand(&mut self, standing: Standing) {
        self.standing = standing;
        self.has_moved = true;
    }
}

pub fn moment() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}
