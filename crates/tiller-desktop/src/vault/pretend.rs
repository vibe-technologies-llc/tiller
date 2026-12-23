use std::{cell::RefCell, collections::HashMap, future::pending, rc::Rc};

use gpui::{App, AppContext as _, Task};

use super::{Entry, Errand, Vault};
use crate::error::DesktopError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Willing,
    Locked,
    Silent,
}

#[derive(Clone, Default)]
pub struct Pretend(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    kept: HashMap<String, Kept>,
    mood: Mood,
    times_asked: usize,
}

struct Kept {
    label: String,
    secret: String,
}

impl Pretend {
    pub fn behave(&self, mood: Mood) {
        self.0.borrow_mut().mood = mood;
    }

    pub fn times_asked(&self) -> usize {
        self.0.borrow().times_asked
    }

    pub fn labels(&self) -> Vec<String> {
        let state = self.0.borrow();

        state.kept.values().map(|kept| kept.label.clone()).collect()
    }

    pub fn holds(&self, text: &str) -> bool {
        let state = self.0.borrow();

        state.kept.values().any(|kept| kept.secret.contains(text))
    }

    fn answer<T: Send + 'static>(
        &self,
        cx: &App,
        willing: impl FnOnce(&mut HashMap<String, Kept>) -> T,
    ) -> Errand<T> {
        let mut state = self.0.borrow_mut();

        state.times_asked += 1;

        match state.mood {
            Mood::Willing => Task::ready(Ok(willing(&mut state.kept))),
            Mood::Locked => Task::ready(Err(DesktopError::SecretStoreStayedLocked)),
            Mood::Silent => cx.background_spawn(pending()),
        }
    }
}

impl Vault for Pretend {
    fn named(&self, entry: &Entry, name: &str) -> String {
        entry.label(name)
    }

    fn read(&self, entry: &Entry, cx: &App) -> Errand<Option<String>> {
        self.answer(cx, |kept| {
            kept.get(&entry.place()).map(|kept| kept.secret.clone())
        })
    }

    fn write(&self, entry: &Entry, name: &str, secret: String, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            let label = entry.label(name);

            kept.insert(entry.place(), Kept { label, secret });
        })
    }

    fn rename(&self, entry: &Entry, name: &str, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            if let Some(kept) = kept.get_mut(&entry.place()) {
                kept.label = entry.label(name);
            }
        })
    }

    fn forget(&self, entry: &Entry, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            kept.remove(&entry.place());
        })
    }
}
