use std::mem;

use serde_json::{Value, json};
use tiller_gcode::check::Tests;
use tiller_protocol::calls::database::{DeleteItem, GetItem, ItemKey, PRICES_NAMESPACE, PostItem};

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

    pub fn may_have_changed_since_asked(&mut self) {
        self.is_wanted = true;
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

    pub fn become_as_written(&mut self, written: impl FnOnce(&T) -> T) -> bool {
        let Some(written) = self.kept.as_ref().map(written) else {
            return false;
        };

        let is_new = self.kept.as_ref() != Some(&written);

        self.kept = Some(written);
        is_new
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

    pub fn carry_out(&self, drawer: &mut Value) {
        let key = match self {
            Self::Post(item) => &item.key,
            Self::Delete(item) => &item.key,
        };
        let ItemKey::Listed(place) = key else {
            return;
        };
        let Some((last, above)) = place.split_last() else {
            return;
        };

        let above = above
            .iter()
            .fold(drawer, |place, part| &mut an_object(place)[part]);

        match self {
            Self::Post(item) => an_object(above)[last] = item.value.clone(),

            Self::Delete(_) => {
                if let Some(above) = above.as_object_mut() {
                    above.remove(last);
                }
            }
        }
    }
}

impl Drawer {
    pub fn of(namespace: &str) -> Option<Self> {
        [Self::Prices, Self::Settings]
            .into_iter()
            .find(|drawer| drawer.namespace() == namespace)
    }

    pub fn everything_on_it(self) -> GetItem {
        GetItem {
            namespace: self.namespace().to_owned(),
            key: None,
        }
    }

    pub fn put(self, place: &[&str], value: Value) -> Write {
        Write::Post(PostItem {
            namespace: self.namespace().to_owned(),
            key: key(place),
            value,
        })
    }

    pub fn clear(self, place: &[&str]) -> Write {
        Write::Delete(DeleteItem {
            namespace: self.namespace().to_owned(),
            key: key(place),
        })
    }

    fn namespace(self) -> &'static str {
        match self {
            Self::Prices => PRICES_NAMESPACE,
            Self::Settings => Tests::NAMESPACE,
        }
    }
}

fn an_object(value: &mut Value) -> &mut Value {
    if !value.is_object() {
        *value = json!({});
    }

    value
}

pub(crate) fn key(place: &[&str]) -> ItemKey {
    ItemKey::Listed(place.iter().map(|part| (*part).to_owned()).collect())
}
