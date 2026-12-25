use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Notice, PriceForm, Ticket};
use tiller_protocol::calls::printer::Acknowledged;

use super::core::Core;
use crate::{Pressed, ShownPriceForm};

#[derive(uniffi::Object)]
pub struct PrinterPriceForm {
    core: Arc<Core>,
    form: Mutex<PriceForm>,
    saved: Mutex<Option<Vec<Ticket<Acknowledged>>>>,
}

impl PrinterPriceForm {
    pub(super) fn new(core: Arc<Core>, form: PriceForm) -> Arc<Self> {
        Arc::new(Self {
            core,
            form: Mutex::new(form),
            saved: Mutex::default(),
        })
    }

    fn change(&self, change: impl FnOnce(&mut PriceForm)) {
        change(&mut self.form.lock());
        *self.saved.lock() = None;
        self.core.bell.nudge();
    }

    fn is_waiting(&self) -> bool {
        let saved = self.saved.lock();

        saved.iter().flatten().any(Ticket::is_waiting)
    }

    fn is_kept(&self) -> bool {
        self.saved.lock().as_ref().is_some_and(|saved| {
            saved
                .iter()
                .all(|ticket| matches!(ticket.outcome(), Some(Ok(_))))
        })
    }

    fn problem(&self) -> Option<String> {
        self.saved.lock().iter().flatten().find_map(|ticket| {
            let error = ticket.outcome()?.as_ref().err()?;

            Some(Notice::of_a_problem(PriceForm::TITLE, error).words)
        })
    }
}

#[uniffi::export]
impl PrinterPriceForm {
    pub fn shown(&self) -> ShownPriceForm {
        self.core.look(|view| {
            let form = self.form.lock();
            let refused = view
                .session
                .refuses_new_prices()
                .map(|reason| reason.to_string())
                .or_else(|| self.problem());

            ShownPriceForm::of(&form, refused, self.is_waiting(), self.is_kept())
        })
    }

    pub fn price(&self, material: u32) -> String {
        self.form.lock().price(material as usize).to_owned()
    }

    pub fn sign(&self) -> String {
        self.form.lock().sign().to_owned()
    }

    pub fn type_price(&self, material: u32, text: String) {
        self.change(|form| form.type_price(material as usize, text));
    }

    pub fn type_sign(&self, text: String) {
        self.change(|form| form.type_sign(text));
    }

    pub fn choose_style(&self, style: u32) {
        self.change(|form| form.choose_style(style as usize));
    }

    pub fn save(&self) -> Option<Pressed> {
        if self.is_waiting() {
            return Some(Pressed::Sent);
        }

        let Some(changes) = self.form.lock().enter() else {
            self.core.bell.nudge();
            return None;
        };
        let mut sent = Vec::new();

        for change in &changes {
            let (pressed, ticket) = self.core.change_prices(change);

            let Some(ticket) = ticket else {
                *self.saved.lock() = None;
                return Some(pressed);
            };

            sent.push(ticket);
        }

        *self.saved.lock() = Some(sent);
        self.core.bell.nudge();

        Some(Pressed::Sent)
    }
}
