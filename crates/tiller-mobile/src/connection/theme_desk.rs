use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::ThemeForm;
use tiller_theme::Token;

use super::{core::Core, sending::Sending};
use crate::{Pressed, PrinterThemeText, ShownThemeForm};

#[derive(uniffi::Object)]
pub struct PrinterThemeForm {
    core: Arc<Core>,
    form: Mutex<ThemeForm>,
    sending: Sending,
}

impl PrinterThemeForm {
    pub(super) fn new(core: Arc<Core>, form: ThemeForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            form: Mutex::new(form),
            sending: Sending::default(),
        })
    }

    fn change(&self, change: impl FnOnce(&mut ThemeForm)) {
        change(&mut self.form.lock());
        self.sending.forget();
        self.core.bell.nudge();
    }
}

#[uniffi::export]
impl PrinterThemeForm {
    pub fn shown(&self) -> ShownThemeForm {
        self.core.look(|view| {
            let form = self.form.lock();
            let refused = form
                .problem(view.session)
                .or_else(|| self.sending.problem(form.title()));

            ShownThemeForm::of(
                &form,
                refused,
                self.sending.is_waiting(),
                self.sending.is_kept(),
            )
        })
    }

    pub fn text(&self, slot: PrinterThemeText) -> String {
        let form = self.form.lock();

        match slot {
            PrinterThemeText::Name => form.name().to_owned(),

            PrinterThemeText::Colour { token } => {
                token_of(token).map_or_default(|token| form.text(token).to_owned())
            }
        }
    }

    pub fn type_text(&self, slot: PrinterThemeText, text: String) {
        self.change(|form| match slot {
            PrinterThemeText::Name => form.type_name(text),

            PrinterThemeText::Colour { token } => {
                if let Some(token) = token_of(token) {
                    form.type_colour(token, text);
                }
            }
        });
    }

    pub fn choose_scheme(&self, scheme: u32) {
        if let Some((scheme, _)) = ThemeForm::SCHEMES.get(scheme as usize) {
            self.change(|form| form.choose_scheme(*scheme));
        }
    }

    pub fn save(&self) -> Option<Pressed> {
        self.sending.save(&self.core, || {
            self.core.look(|view| self.form.lock().enter(view.session))
        })
    }
}

fn token_of(token: u32) -> Option<Token> {
    Token::ALL.get(token as usize).copied()
}
