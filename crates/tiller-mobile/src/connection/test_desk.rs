use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{OwnTestForm, OwnTestKind};

use super::{core::Core, sending::Sending};
use crate::{Pressed, ShownOwnTestForm};

#[derive(uniffi::Object)]
pub struct PrinterOwnTestForm {
    core: Arc<Core>,
    form: Mutex<OwnTestForm>,
    sending: Sending,
}

impl PrinterOwnTestForm {
    pub(super) fn new(core: Arc<Core>) -> Arc<Self> {
        Arc::new(Self {
            core,
            form: Mutex::default(),
            sending: Sending::default(),
        })
    }

    fn change(&self, change: impl FnOnce(&mut OwnTestForm)) {
        change(&mut self.form.lock());
        self.sending.forget();
        self.core.bell.nudge();
    }
}

#[uniffi::export]
impl PrinterOwnTestForm {
    pub fn shown(&self) -> ShownOwnTestForm {
        self.core.look(|view| {
            let form = self.form.lock();
            let refused = form
                .problem(view.session)
                .or_else(|| self.sending.problem(OwnTestForm::NEW));

            ShownOwnTestForm::of(
                &form,
                refused,
                self.sending.is_waiting(),
                self.sending.is_kept(),
            )
        })
    }

    pub fn text(&self) -> String {
        self.form.lock().text().to_owned()
    }

    pub fn type_text(&self, text: String) {
        self.change(|form| form.type_text(text));
    }

    pub fn choose_kind(&self, kind: u32) {
        if let Some(kind) = OwnTestKind::ALL.get(kind as usize) {
            self.change(|form| form.choose(*kind));
        }
    }

    pub fn save(&self) -> Option<Pressed> {
        self.sending.save(&self.core, || {
            self.core.look(|view| self.form.lock().enter(view.session))
        })
    }
}
