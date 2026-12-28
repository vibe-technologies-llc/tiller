use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::UserForm;

use super::{core::Core, sending::Sending};
use crate::{Pressed, PrinterUserForm, PrinterUserText, ShownUserForm};

#[derive(uniffi::Object)]
pub struct PrinterUsersForm {
    core: Arc<Core>,
    which: UserForm,
    typed: Mutex<Typed>,
    sending: Sending,
}

#[derive(Default)]
struct Typed {
    first: String,
    new: String,
    again: String,
    problem: Option<String>,
}

impl PrinterUsersForm {
    pub(super) fn new(core: Arc<Core>, which: PrinterUserForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            which: which.into(),
            typed: Mutex::default(),
            sending: Sending::default(),
        })
    }
}

#[uniffi::export]
impl PrinterUsersForm {
    pub fn shown(&self) -> ShownUserForm {
        let is_protected = self.core.is_answering_at().0.is_protected_on_the_way();
        let problem = self
            .typed
            .lock()
            .problem
            .clone()
            .or_else(|| self.sending.problem(self.which.label()));

        ShownUserForm::of(
            self.which,
            is_protected,
            problem,
            self.sending.is_waiting(),
            self.sending.is_kept(),
        )
    }

    pub fn text(&self, slot: PrinterUserText) -> String {
        let typed = self.typed.lock();

        match slot {
            PrinterUserText::First => typed.first.clone(),
            PrinterUserText::New => typed.new.clone(),
            PrinterUserText::Again => typed.again.clone(),
        }
    }

    pub fn type_text(&self, slot: PrinterUserText, text: String) {
        if self.sending.is_waiting() {
            return;
        }

        let mut typed = self.typed.lock();

        match slot {
            PrinterUserText::First => typed.first = text,
            PrinterUserText::New => typed.new = text,
            PrinterUserText::Again => typed.again = text,
        }

        typed.problem = None;
        drop(typed);

        self.sending.forget();
        self.core.bell.nudge();
    }

    pub fn save(&self) -> Option<Pressed> {
        let pressed = self.sending.save(&self.core, || {
            let mut typed = self.typed.lock();

            let entered = self.which.enter(&typed.first, &typed.new, &typed.again);
            let checked =
                entered
                    .map_err(|reason| reason.to_string())
                    .and_then(|action| match self.core.offer(&action).reason() {
                        Some(reason) => Err(reason.to_string()),
                        None => Ok(action),
                    });

            match checked {
                Ok(action) => {
                    typed.problem = None;
                    Some(action)
                }

                Err(problem) => {
                    typed.problem = Some(problem);
                    None
                }
            }
        });

        if let Some(Pressed::Refused { reason }) = &pressed {
            self.typed.lock().problem = Some(reason.clone());
        }

        pressed
    }
}
