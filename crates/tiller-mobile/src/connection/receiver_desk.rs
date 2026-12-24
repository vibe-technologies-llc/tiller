use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Action, ReceiverDeed, ReceiverForm, Session};
use tiller_protocol::calls::notices::{AddReceiver, ChangeReceiver};

use super::{core::Core, sending::Sending};
use crate::{Pressed, PrinterReceiverText, ShownReceiverForm};

#[derive(uniffi::Object)]
pub struct PrinterReceiverForm {
    core: Arc<Core>,
    id: Option<String>,
    form: Mutex<ReceiverForm>,
    sending: Sending,
}

impl PrinterReceiverForm {
    pub(super) fn new(core: Arc<Core>, id: Option<String>, form: ReceiverForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            id,
            form: Mutex::new(form),
            sending: Sending::default(),
        })
    }

    fn refusal(&self, session: &Session) -> Option<String> {
        let deed = match &self.id {
            Some(id) => ReceiverDeed::Change(Box::new(ChangeReceiver {
                id: id.clone(),
                ..ChangeReceiver::default()
            })),
            None => ReceiverDeed::Add(Box::<AddReceiver>::default()),
        };

        session
            .offer(&Action::from(deed))
            .reason()
            .map(ToString::to_string)
    }

    fn change(&self, change: impl FnOnce(&mut ReceiverForm)) {
        change(&mut self.form.lock());
        self.core.bell.nudge();
    }
}

#[uniffi::export]
impl PrinterReceiverForm {
    pub fn shown(&self) -> ShownReceiverForm {
        self.core.look(|view| {
            ShownReceiverForm::of(
                &self.form.lock(),
                self.refusal(view.session),
                self.sending.is_waiting(),
                self.sending.is_kept(),
            )
        })
    }

    pub fn text(&self, slot: PrinterReceiverText) -> String {
        self.form.lock().text(slot.into()).to_owned()
    }

    pub fn type_text(&self, slot: PrinterReceiverText, text: String) {
        self.change(|form| form.type_text(slot.into(), text));
    }

    pub fn choose_service(&self, service: u32) {
        self.change(|form| form.choose_service(service as usize));
    }

    pub fn tick_event(&self, event: u32, is_on: bool) {
        self.change(|form| form.tick_event(event as usize, is_on));
    }

    pub fn set_quiet(&self, is_quiet: bool) {
        self.change(|form| form.set_quiet(is_quiet));
    }

    pub fn choose_picture(&self, picture: u32) {
        self.change(|form| form.choose_picture(picture as usize));
    }

    pub fn save(&self) -> Option<Pressed> {
        self.sending.save(&self.core, || {
            self.core.look(|view| self.form.lock().enter(view.session))
        })
    }
}
