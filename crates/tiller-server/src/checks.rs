mod kept;
mod line;

use std::{collections::VecDeque, sync::Arc};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tiller_files::RelativePath;
use tiller_gcode::check::{Printer, Tests, VERSION};
use tiller_protocol::calls::checks::GcodeReport;
use tiller_store::{GcodeCheck, Store};
use tokio::sync::{Notify, watch};

use self::line::Line;
use crate::{Limits, turns::Turns};

const REMEMBERED_AT_MOST: usize = 32;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PrinterAsTold {
    pub settings: Value,
    pub instructions: Vec<String>,
    pub has_every_instruction: bool,
}

impl PrinterAsTold {
    pub fn nothing() -> Self {
        Self {
            settings: json!({}),
            instructions: Vec::new(),
            has_every_instruction: false,
        }
    }

    pub fn printer(&self) -> Printer {
        let printer = Printer::from_settings(&self.settings);

        if self.has_every_instruction {
            printer.with_every_instruction(&self.instructions)
        } else {
            printer.with_help(&self.instructions)
        }
    }
}

#[derive(Debug)]
pub struct KnownPrinter {
    pub told: Arc<PrinterAsTold>,
    pub tests: Tests,
    pub fingerprint: u128,
}

impl KnownPrinter {
    fn new(told: Arc<PrinterAsTold>, tests: Tests) -> Result<Self, serde_json::Error> {
        let mut what_matters = serde_json::to_vec(&told.printer())?;

        if tests != Tests::default() {
            serde_json::to_writer(&mut what_matters, &tests)?;
        }

        let fingerprint = Sha256::digest(&what_matters)
            .iter()
            .take(size_of::<u128>())
            .fold(0, |sum, byte| sum << 8 | u128::from(*byte));

        Ok(Self {
            told,
            tests,
            fingerprint,
        })
    }

    pub fn is_what_it_was_made_for(&self, check: &GcodeCheck) -> bool {
        check.checker == VERSION && check.printer == self.fingerprint
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Found(Box<GcodeReport>),
    Failed(String),
}

struct Remembered {
    file: u128,
    printer: u128,
    outcome: Outcome,
}

pub struct Checks {
    pub macros: Turns,
    tests: Mutex<Tests>,
    printer: watch::Sender<Option<Arc<KnownPrinter>>>,
    line: Mutex<Line>,
    is_wanted: Notify,
    look_over: Notify,
    newest_unasked: usize,
    remembered: Mutex<VecDeque<Remembered>>,
}

impl Checks {
    pub fn open(limits: &Limits, store: &Store) -> Self {
        Self {
            macros: Turns::new(1, limits.macros_waiting_to_be_tried),
            tests: Mutex::new(kept::kept_in(store).unwrap_or_default()),
            printer: watch::Sender::new(None),
            line: Mutex::new(Line::new(limits.files_waiting_for_a_check)),
            is_wanted: Notify::new(),
            look_over: Notify::new(),
            newest_unasked: limits.newest_files_checked_unasked,
            remembered: Mutex::default(),
        }
    }

    pub fn printer(&self) -> Option<Arc<KnownPrinter>> {
        self.printer.borrow().clone()
    }

    pub fn watch_the_printer(&self) -> watch::Receiver<Option<Arc<KnownPrinter>>> {
        self.printer.subscribe()
    }

    pub fn tests(&self) -> Tests {
        self.tests.lock().clone()
    }

    pub fn meet(&self, told: PrinterAsTold) {
        let tests = self.tests.lock();

        self.now_judges_by(Arc::new(told), tests.clone());
    }

    pub fn follow(&self, store: &Store) {
        let mut tests = self.tests.lock();

        let Some(kept) = kept::kept_in(store).filter(|kept| *kept != *tests) else {
            return;
        };

        *tests = kept;

        if let Some(known) = self.printer() {
            self.now_judges_by(Arc::clone(&known.told), tests.clone());
        }
    }

    fn now_judges_by(&self, told: Arc<PrinterAsTold>, tests: Tests) {
        let printer = match KnownPrinter::new(told, tests) {
            Ok(printer) => printer,

            Err(error) => {
                tracing::warn!(%error, "the printer's limits cannot be written down");
                return;
            }
        };

        let is_another = self.printer.send_if_modified(|known| {
            let is_another = known
                .as_ref()
                .is_none_or(|known| known.fingerprint != printer.fingerprint);

            *known = Some(Arc::new(printer));
            is_another
        });

        if is_another {
            self.look_over();
        }
    }

    pub fn want(&self, file: RelativePath) {
        self.line.lock().want(file);
        self.is_wanted.notify_one();
    }

    pub fn want_unasked(&self, newest_first: Vec<RelativePath>) {
        self.line
            .lock()
            .want_last(newest_first.into_iter().take(self.newest_unasked));
        self.is_wanted.notify_one();
    }

    pub async fn until_one_is_wanted(&self) {
        while !self.line.lock().is_waited_in() {
            self.is_wanted.notified().await;
        }
    }

    pub fn next(&self) -> Option<InHand<'_>> {
        let file = self.line.lock().call_the_next()?;

        Some(InHand { file, checks: self })
    }

    pub fn is_in_hand(&self, file: &RelativePath) -> bool {
        self.line.lock().is_called(file)
    }

    pub fn look_over(&self) {
        self.look_over.notify_one();
    }

    pub async fn asked_to_look_over(&self) {
        self.look_over.notified().await;
    }

    pub fn keep_in_mind(&self, file: u128, printer: u128, outcome: Outcome) {
        let mut results = self.remembered.lock();

        results.retain(|known| known.file != file);
        results.truncate(REMEMBERED_AT_MOST - 1);
        results.push_front(Remembered {
            file,
            printer,
            outcome,
        });
    }

    pub fn in_mind(&self, file: u128, printer: u128) -> Option<Outcome> {
        self.remembered
            .lock()
            .iter()
            .find(|known| known.file == file && known.printer == printer)
            .map(|known| known.outcome.clone())
    }
}

pub struct InHand<'a> {
    pub file: RelativePath,
    checks: &'a Checks,
}

impl InHand<'_> {
    pub fn put_back(self) {
        self.checks.want(self.file.clone());
    }
}

impl Drop for InHand<'_> {
    fn drop(&mut self) {
        self.checks.line.lock().is_done();
    }
}
