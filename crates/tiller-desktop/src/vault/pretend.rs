use std::{cell::RefCell, collections::HashMap, future::pending, rc::Rc};

use gpui::{App, AppContext as _, Task};
use tiller_link::Address;

use super::{Errand, Vault, label};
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
    kept: HashMap<String, Entry>,
    mood: Mood,
    times_asked: usize,
}

struct Entry {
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

        state
            .kept
            .values()
            .map(|entry| entry.label.clone())
            .collect()
    }

    pub fn holds(&self, text: &str) -> bool {
        let state = self.0.borrow();

        state.kept.values().any(|entry| entry.secret.contains(text))
    }

    fn answer<T: Send + 'static>(
        &self,
        cx: &App,
        willing: impl FnOnce(&mut HashMap<String, Entry>) -> T,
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
    fn entry(&self, _: &Address, name: &str) -> String {
        label(name)
    }

    fn read(&self, address: &Address, cx: &App) -> Errand<Option<String>> {
        self.answer(cx, |kept| {
            kept.get(&address.to_string())
                .map(|entry| entry.secret.clone())
        })
    }

    fn write(&self, address: &Address, name: &str, secret: String, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            let label = label(name);

            kept.insert(address.to_string(), Entry { label, secret });
        })
    }

    fn rename(&self, address: &Address, name: &str, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            if let Some(entry) = kept.get_mut(&address.to_string()) {
                entry.label = label(name);
            }
        })
    }

    fn forget(&self, address: &Address, cx: &App) -> Errand<()> {
        self.answer(cx, |kept| {
            kept.remove(&address.to_string());
        })
    }
}
