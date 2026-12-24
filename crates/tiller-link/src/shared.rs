use std::{
    mem,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_channel::{Receiver, Sender};
use parking_lot::Mutex;
use tiller_client::{CloudflarePass, Likeness, Place, Session, SessionError, Stranger};
use tokio::sync::{Notify, watch};

use crate::{LinkError, News, PassNews, Standing};

pub struct Shared {
    state: Mutex<State>,
    outgoing: Notify,
    doubt: Notify,
    homesick: Notify,
    closing: watch::Sender<bool>,
    news: Sender<()>,
}

struct State {
    session: Session,
    standing: Standing,
    has_moved: bool,
    pass: Option<CloudflarePass>,
    pass_was_over: bool,
    pass_news: Option<PassNews>,
    likeness: Option<Likeness>,
    matched: bool,
}

pub enum Identity {
    Ask([u8; 32]),
    Checked { key: Option<String>, matched: bool },
}

impl Identity {
    fn proves(&self, known: &str) -> bool {
        matches!(self, Self::Checked {key: Some(key), ..} if key == known)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Showing {
    AKey,
    AKeyWhenAsked,
}

impl Shared {
    pub fn new(
        session: Session,
        pass: Option<CloudflarePass>,
        likeness: Option<Likeness>,
    ) -> (Self, Receiver<()>) {
        let (news, woken) = async_channel::bounded(1);
        let state = State {
            session,
            standing: Standing::Connecting { after: None },
            has_moved: true,
            pass,
            pass_was_over: false,
            pass_news: None,
            likeness,
            matched: false,
        };

        let shared = Self {
            state: Mutex::new(state),
            outgoing: Notify::new(),
            doubt: Notify::new(),
            homesick: Notify::new(),
            closing: watch::Sender::new(false),
            news,
        };

        shared.tell();
        (shared, woken)
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        look(&self.state.lock().session)
    }

    pub fn read_with_standing<T>(&self, look: impl FnOnce(&Session, &Standing) -> T) -> T {
        let state = self.state.lock();

        look(&state.session, &state.standing)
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

        let after = match mem::replace(&mut state.standing, Standing::Closed) {
            Standing::Waiting { problem, .. } => Some(problem),
            Standing::Connecting { after } => after,
            Standing::Connected(_) | Standing::Closed => None,
        };

        state.stand(Standing::Connecting { after });
        drop(state);
        self.tell();
    }

    pub fn opened(
        &self,
        place: Place,
        showing: Showing,
        identity: &Identity,
    ) -> Result<(), LinkError> {
        self.state.lock().open(place, showing, identity)?;
        self.outgoing.notify_one();
        self.tell();
        Ok(())
    }

    pub fn change_over_if_all_is_said(
        &self,
        place: Place,
        showing: Showing,
        identity: &Identity,
    ) -> Result<bool, LinkError> {
        let mut state = self.state.lock();

        if state.session.has_unsent() || self.is_closing() {
            return Ok(false);
        }

        state.open(place, showing, identity)?;
        drop(state);
        self.outgoing.notify_one();
        self.tell();
        Ok(true)
    }

    pub fn pass(&self) -> Option<CloudflarePass> {
        self.state.lock().pass.clone()
    }

    pub fn pass_was_over(&self) -> bool {
        self.state.lock().pass_was_over
    }

    pub fn take_pass(&self, pass: Option<CloudflarePass>) {
        let mut state = self.state.lock();

        state.pass = pass;
        state.pass_was_over = false;
        state.pass_news = None;
        drop(state);
        self.doubt();
    }

    pub fn pass_is_renewed(&self, old: &CloudflarePass, renewed: CloudflarePass) -> bool {
        self.replace_pass(old, Some(renewed.clone()), PassNews::Renewed(renewed))
    }

    pub fn pass_is_over(&self, old: &CloudflarePass) -> bool {
        self.replace_pass(old, None, PassNews::Over)
    }

    fn replace_pass(
        &self,
        old: &CloudflarePass,
        new: Option<CloudflarePass>,
        news: PassNews,
    ) -> bool {
        let mut state = self.state.lock();

        let is_still_held = state
            .pass
            .as_ref()
            .is_some_and(|held| held.token().reveal() == old.token().reveal());

        if is_still_held {
            state.pass_was_over = new.is_none();
            state.pass = new;
            state.pass_news = Some(news);
        }

        drop(state);
        self.tell();
        is_still_held
    }

    pub fn likeness(&self) -> Option<Likeness> {
        self.state.lock().likeness.clone()
    }

    pub fn take_likeness(&self, likeness: Likeness) {
        self.state.lock().likeness = Some(likeness);
        self.doubt();
    }

    pub fn ended(&self, standing: Standing) {
        let mut state = self.state.lock();

        state.session.closed();
        state.stand(standing);
        drop(state);
        self.tell();
    }

    pub fn received(&self, text: &str) -> Result<Option<Stranger>, SessionError> {
        let mut state = self.state.lock();

        let received = state.session.received(moment(), text);
        let stranger = state.compare_the_likeness();

        drop(state);
        self.outgoing.notify_one();
        self.tell();
        received.map(|()| stranger)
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
        self.homesick.notify_one();
    }

    pub async fn homesick(&self) {
        self.homesick.notified().await;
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
            pass: state.pass_news.take(),
        }
    }

    fn tell(&self) {
        let _one_waiting_is_enough = self.news.try_send(());
    }
}

impl State {
    fn open(
        &mut self,
        place: Place,
        showing: Showing,
        identity: &Identity,
    ) -> Result<(), LinkError> {
        if let Some(key) = self
            .likeness
            .as_ref()
            .and_then(|known| known.public_key.as_deref())
            && !identity.proves(key)
        {
            return Err(LinkError::LikenessChanged);
        }

        match showing {
            Showing::AKey => self.session.opened(moment()),
            Showing::AKeyWhenAsked => self.session.opened_without_showing_a_key(moment()),
        }

        self.matched = match identity {
            Identity::Ask(number) => {
                self.session.ask_for_proof(*number);
                self.likeness.as_ref().is_none_or(Likeness::is_unknown)
            }

            Identity::Checked { key, matched } => {
                self.session.recognised_by(key.clone());
                *matched
            }
        };

        let expects_no_key = place == Place::Home
            && self
                .likeness
                .as_ref()
                .is_some_and(|likeness| likeness.needs_no_key);

        self.session.expects_no_key(expects_no_key);
        self.stand(Standing::Connected(place));
        Ok(())
    }

    fn compare_the_likeness(&mut self) -> Option<Stranger> {
        let seen = self
            .session
            .take_likeness()
            .filter(|seen| !seen.is_unknown())?;
        let known = self.likeness.get_or_insert_default();

        if self.matched && known.public_key.is_none() {
            known.public_key.clone_from(&seen.public_key);
        }

        if known.follow(&seen) {
            self.matched = true;
            return None;
        }

        if known.may_be(&seen) {
            return None;
        }

        if self.standing.place() == Some(Place::Away)
            && known.public_key.is_none()
            && seen.public_key.is_none()
        {
            *known = seen;
            return None;
        }

        Some(Stranger {
            seen,
            was_shown_the_key: self.session.has_shown_its_key(),
            proof_failed: false,
        })
    }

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
