use std::mem;

use serde_json::Value;
use tiller_protocol::calls::database::{DeleteItem, GetItem, ItemKey, PostItem};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Awaited {
    #[default]
    Nothing,
    Answer,
    OutdatedAnswer,
}

#[derive(Debug)]
pub(crate) struct KeptReading<T> {
    kept: Option<T>,
    problem: Option<String>,
    is_wanted: bool,
    awaited: Awaited,
}

impl<T> Default for KeptReading<T> {
    fn default() -> Self {
        Self {
            kept: None,
            problem: None,
            is_wanted: true,
            awaited: Awaited::Nothing,
        }
    }
}

impl<T: PartialEq> KeptReading<T> {
    pub fn kept(&self) -> Option<&T> {
        self.kept.as_ref()
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn look_again(&mut self) {
        self.is_wanted |= self.awaited == Awaited::Nothing;
    }

    pub fn were_changed(&mut self) {
        self.is_wanted = true;

        if self.awaited == Awaited::Answer {
            self.awaited = Awaited::OutdatedAnswer;
        }
    }

    pub fn lost(&mut self) {
        self.is_wanted = true;
        self.awaited = Awaited::Nothing;
    }

    pub fn asks(&mut self) -> bool {
        let asks = self.is_wanted && self.awaited == Awaited::Nothing;

        if asks {
            self.is_wanted = false;
            self.awaited = Awaited::Answer;
        }

        asks
    }

    pub fn took(&mut self, answer: Result<T, String>) -> bool {
        if mem::take(&mut self.awaited) != Awaited::Answer {
            return false;
        }

        match answer {
            Ok(kept) => {
                let had_a_problem = self.problem.take().is_some();
                let is_new = self.kept.as_ref() != Some(&kept);

                self.kept = Some(kept);
                had_a_problem || is_new
            }

            Err(problem) => self.problem.replace(problem.clone()) != Some(problem),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drawer {
    Prices,
    Settings,
}

#[derive(Clone, Debug)]
pub(crate) enum Write {
    Post(PostItem),
    Delete(DeleteItem),
}

impl Write {
    pub fn takes_away(&self) -> bool {
        matches!(self, Self::Delete(_))
    }
}

impl Drawer {
    pub fn everything_on_it(self) -> GetItem {
        GetItem {
            namespace: self.namespace(),
            key: None,
        }
    }

    pub fn put(self, place: &[&str], value: Value) -> Write {
        Write::Post(PostItem {
            namespace: self.namespace(),
            key: key(place),
            value,
        })
    }

    pub fn clear(self, place: &[&str]) -> Write {
        Write::Delete(DeleteItem {
            namespace: self.namespace(),
            key: key(place),
        })
    }

    fn namespace(self) -> String {
        match self {
            Self::Prices => "tiller_prices",
            Self::Settings => "tiller_settings",
        }
        .to_owned()
    }
}

pub(crate) fn key(place: &[&str]) -> ItemKey {
    ItemKey::Listed(place.iter().map(|part| (*part).to_owned()).collect())
}
