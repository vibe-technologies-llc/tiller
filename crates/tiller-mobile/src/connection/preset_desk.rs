use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::PresetForm;

use super::{core::Core, sending::Sending};
use crate::{Pressed, PrinterPresetText, ShownPresetForm};

#[derive(uniffi::Object)]
pub struct PrinterPresetForm {
    core: Arc<Core>,
    form: Mutex<PresetForm>,
    sending: Sending,
}

impl PrinterPresetForm {
    pub(super) fn new(core: Arc<Core>, form: PresetForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            form: Mutex::new(form),
            sending: Sending::default(),
        })
    }

    fn change(&self, change: impl FnOnce(&mut PresetForm)) {
        change(&mut self.form.lock());
        self.sending.forget();
        self.core.bell.nudge();
    }
}

#[uniffi::export]
impl PrinterPresetForm {
    pub fn shown(&self) -> ShownPresetForm {
        self.core.look(|view| {
            let form = self.form.lock();
            let refused = form
                .problem(view.session)
                .or_else(|| self.sending.problem(form.title()));

            ShownPresetForm::of(
                &form,
                refused,
                self.sending.is_waiting(),
                self.sending.is_kept(),
            )
        })
    }

    pub fn text(&self, slot: PrinterPresetText) -> String {
        let form = self.form.lock();

        match slot {
            PrinterPresetText::Name => form.name().to_owned(),
            PrinterPresetText::Heater { heater } => form.target(heater as usize).to_owned(),
        }
    }

    pub fn type_text(&self, slot: PrinterPresetText, text: String) {
        self.change(|form| match slot {
            PrinterPresetText::Name => form.type_name(text),
            PrinterPresetText::Heater { heater } => form.type_target(heater as usize, text),
        });
    }

    pub fn save(&self) -> Option<Pressed> {
        self.sending.save(&self.core, || {
            self.core.look(|view| self.form.lock().enter(view.session))
        })
    }
}
