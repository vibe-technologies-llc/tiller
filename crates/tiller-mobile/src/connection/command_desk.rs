use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{CommandLine, Vocabulary};

use super::core::Core;
use crate::{ShownCommandLine, shown::bytes_before};

#[derive(uniffi::Object)]
pub struct PrinterCommandLine {
    core: Arc<Core>,
    line: Mutex<CommandLine>,
}

impl PrinterCommandLine {
    pub(super) fn new(core: Arc<Core>) -> Arc<Self> {
        Arc::new(Self {
            core,
            line: Mutex::default(),
        })
    }

    fn with_the_words<T>(&self, change: impl FnOnce(&mut CommandLine, &Vocabulary) -> T) -> T {
        let vocabulary = self.core.look(|view| Vocabulary::of(view.session));

        change(&mut self.line.lock(), &vocabulary)
    }
}

#[uniffi::export]
impl PrinterCommandLine {
    pub fn shown(&self) -> ShownCommandLine {
        let refused = self.core.look(|view| {
            view.session
                .refuses_what_is_typed()
                .map(|reason| reason.to_string())
        });

        ShownCommandLine::of(&self.line.lock(), refused)
    }

    pub fn typed(&self, text: String, cursor: u32) {
        let cursor = bytes_before(&text, cursor);

        self.with_the_words(|line, vocabulary| line.typed(&text, cursor, vocabulary));
    }

    pub fn put(&self, text: String) {
        self.line.lock().put(&text);
    }

    pub fn up(&self) {
        self.with_the_words(CommandLine::up);
    }

    pub fn down(&self) {
        self.with_the_words(CommandLine::down);
    }

    pub fn take(&self, index: u32) -> bool {
        self.with_the_words(|line, vocabulary| line.take(index as usize, vocabulary))
    }

    pub fn enter(&self) -> Option<String> {
        self.with_the_words(CommandLine::enter)
    }

    pub fn sent(&self) {
        self.line.lock().sent();
    }
}
