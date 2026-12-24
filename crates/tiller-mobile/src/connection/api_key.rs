use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use tiller_client::{ShownKey, UsersCard};

use super::{core::Core, sending::Sending, view::View};
use crate::{Pressed, ShownApiKey};

#[derive(Default)]
pub struct Held {
    key: Option<(ShownKey, u64)>,
    sending: Arc<Sending>,
}

pub type Holder = Weak<Mutex<Held>>;

#[derive(uniffi::Object)]
pub struct PrinterApiKey {
    core: Arc<Core>,
    held: Arc<Mutex<Held>>,
}

impl Held {
    pub fn let_go(&mut self) {
        self.key = None;
        self.sending = Arc::default();
    }

    fn revealed(&mut self, view: &View) -> Option<String> {
        let (_, shown_at) = self.key.as_ref()?;

        if revision(view) != Some(*shown_at) {
            self.let_go();
            return None;
        }

        let (key, _) = self.key.as_ref()?;

        key.revealed()
            .filter(|_| self.sending.is_kept())
            .map(str::to_owned)
    }
}

impl PrinterApiKey {
    pub(super) fn new(core: Arc<Core>) -> Arc<Self> {
        let held = Arc::default();

        core.look_after(Arc::downgrade(&held));

        Arc::new(Self { core, held })
    }
}

#[uniffi::export]
impl PrinterApiKey {
    pub fn shown(&self) -> ShownApiKey {
        self.core.look(|view| {
            let mut held = self.held.lock();

            let is_visible = held.revealed(view).is_some();

            ShownApiKey::of(view, is_visible, held.sending.is_waiting())
        })
    }

    pub fn revealed(&self) -> Option<String> {
        self.core.look(|view| self.held.lock().revealed(view))
    }

    pub fn show(&self) -> Pressed {
        let Some(shown_at) = self.core.look(revision) else {
            return Pressed::Refused {
                reason: UsersCard::NOT_READ.to_owned(),
            };
        };

        let key = ShownKey::default();
        let (pressed, ticket) = self.core.press_without_keeping(key.show());
        let mut held = self.held.lock();
        let sending = Sending::default();

        sending.hold(ticket);
        held.key = Some((key, shown_at));
        held.sending = Arc::new(sending);

        pressed
    }

    pub fn hide(&self) {
        self.held.lock().let_go();
        self.core.bell.nudge();
    }
}

fn revision(view: &View) -> Option<u64> {
    UsersCard::of(view.session, view.seconds_east()).map(|card| card.key_revision)
}
