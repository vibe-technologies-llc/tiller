use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{PrintImport, SessionError, Ticket, format};
use tiller_protocol::calls::history::{HistoryImported, ImportHistory};

use super::core::Core;
use crate::ShownPrintImport;

#[derive(uniffi::Object)]
pub struct PrinterPrintImport {
    core: Arc<Core>,
    typed: Mutex<Typed>,
}

#[derive(Default)]
struct Typed {
    entered: PrintImport,
    problem: Option<String>,
    asked: Option<Ticket<HistoryImported>>,
}

impl Typed {
    fn is_waiting(&self) -> bool {
        self.asked.as_ref().is_some_and(Ticket::is_waiting)
    }

    fn outcome(&mut self) -> Option<Result<Vec<String>, String>> {
        let outcome = self.asked.as_ref()?.outcome()?;

        Some(match outcome {
            Ok(imported) => {
                self.entered.api_key.clear();
                Ok(PrintImport::what_came(imported))
            }

            Err(problem) => Err(PrintImport::problem(problem)),
        })
    }
}

impl PrinterPrintImport {
    pub(super) fn new(core: Arc<Core>) -> Arc<Self> {
        Arc::new(Self {
            core,
            typed: Mutex::default(),
        })
    }

    fn change(&self, change: impl FnOnce(&mut PrintImport)) {
        let mut typed = self.typed.lock();

        change(&mut typed.entered);

        if !typed.is_waiting() {
            typed.problem = None;
            typed.asked = None;
        }

        drop(typed);
        self.core.bell.nudge();
    }

    fn ask(&self, call: &ImportHistory) -> Result<Ticket<HistoryImported>, String> {
        let words = |problem: SessionError| format::sentence(&problem.to_string());

        let run = self
            .core
            .open_run()
            .ok_or_else(|| words(SessionError::NotConnected))?;
        let mut desk = run.desk.lock();

        let ticket = run.link.call(call).map_err(words)?;

        desk.await_the_answer(ticket.id());
        Ok(ticket)
    }
}

#[uniffi::export]
impl PrinterPrintImport {
    pub fn shown(&self) -> ShownPrintImport {
        let mut typed = self.typed.lock();

        let (came, refused) = match typed.outcome() {
            Some(Ok(came)) => (Some(came), None),
            Some(Err(problem)) => (None, Some(problem)),
            None => (None, None),
        };

        ShownPrintImport::of(typed.problem.clone().or(refused), came, typed.is_waiting())
    }

    pub fn address(&self) -> String {
        self.typed.lock().entered.address.clone()
    }

    pub fn api_key(&self) -> String {
        let mut typed = self.typed.lock();

        typed.outcome();
        typed.entered.api_key.clone()
    }

    pub fn type_address(&self, text: String) {
        self.change(|entered| entered.address = text);
    }

    pub fn type_api_key(&self, text: String) {
        self.change(|entered| entered.api_key = text);
    }

    pub fn send(&self) {
        let mut typed = self.typed.lock();

        if typed.is_waiting() || matches!(typed.outcome(), Some(Ok(_))) {
            return;
        }

        typed.asked = None;

        match typed.entered.call() {
            None => typed.problem = Some(PrintImport::NO_ADDRESS.to_owned()),

            Some(call) => match self.ask(&call) {
                Ok(ticket) => {
                    typed.problem = None;
                    typed.asked = Some(ticket);
                }

                Err(problem) => typed.problem = Some(problem),
            },
        }

        drop(typed);
        self.core.bell.nudge();
    }
}
