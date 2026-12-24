use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::NetworkCameraForm;

use super::{core::Core, sending::Sending};
use crate::{Pressed, PrinterCameraText, ShownNetworkCameraForm};

#[derive(uniffi::Object)]
pub struct PrinterCameraForm {
    core: Arc<Core>,
    form: Mutex<NetworkCameraForm>,
    sending: Sending,
}

impl PrinterCameraForm {
    pub(super) fn new(core: Arc<Core>, form: NetworkCameraForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            form: Mutex::new(form),
            sending: Sending::default(),
        })
    }
}

#[uniffi::export]
impl PrinterCameraForm {
    pub fn shown(&self) -> ShownNetworkCameraForm {
        self.core.look(|view| {
            let form = self.form.lock();

            ShownNetworkCameraForm::of(
                &form,
                form.refused(view.session),
                self.sending.is_waiting(),
                self.sending.is_kept(),
            )
        })
    }

    pub fn text(&self, slot: PrinterCameraText) -> String {
        let form = self.form.lock();

        match slot {
            PrinterCameraText::Address => form.address(),
            PrinterCameraText::Name => form.name(),
            PrinterCameraText::User => form.user(),
            PrinterCameraText::Password => form.password(),
        }
        .to_owned()
    }

    pub fn type_text(&self, slot: PrinterCameraText, text: String) {
        if self.sending.is_waiting() {
            return;
        }

        let mut form = self.form.lock();

        match slot {
            PrinterCameraText::Address => form.type_address(text),
            PrinterCameraText::Name => form.type_name(text),
            PrinterCameraText::User => form.type_user(text),
            PrinterCameraText::Password => form.type_password(text),
        }

        drop(form);

        self.sending.forget();
        self.core.bell.nudge();
    }

    pub fn save(&self) -> Option<Pressed> {
        self.sending.save_a_secret(&self.core, || {
            self.core.look(|view| self.form.lock().enter(view.session))
        })
    }
}
