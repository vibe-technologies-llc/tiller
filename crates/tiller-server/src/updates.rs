mod error;
mod looking;
mod moving;
mod places;
mod recovering;
mod release;
mod restarting;
mod status;
mod telling;
mod undoing;

use std::collections::BTreeMap;

use parking_lot::Mutex;
use serde::Serialize;
use tiller_machine::Tools;
use tiller_store::{KnownUpdate, Store, StoreError, UnfinishedUpdate};
use tokio::sync::{Notify, watch};

pub use self::error::UpdateError;
pub(crate) use self::{
    looking::{follow_places, refresh},
    moving::{go_back, go_forward, go_forward_with_all},
    recovering::{plan, recover},
    status::{status, warnings},
    undoing::undo_what_is_owed,
};
use crate::{ApiError, App, Host};

pub(crate) const KLIPPER: &str = tiller_config::KLIPPER;
pub(crate) const SYSTEM: &str = "system";
pub(crate) const TILLER: &str = "tiller";

pub(crate) struct Updates {
    tools: Tools,
    turn: watch::Sender<Option<Doing>>,
    known: Mutex<BTreeMap<String, KnownUpdate>>,
    unfinished: Mutex<BTreeMap<String, UnfinishedUpdate>>,
    is_owed: Notify,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Doing {
    what: String,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Changing,
    Reading,
    ReadingUnasked,
}

#[must_use = "somebody else may begin once it is dropped"]
pub(crate) struct Turn<'a>(&'a Updates);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.turn.send_replace(None);
    }
}

impl Updates {
    pub(crate) fn open(host: &Host, store: &Store) -> Result<Self, StoreError> {
        Ok(Self {
            tools: host.tools().clone(),
            turn: watch::Sender::default(),
            known: Mutex::new(store.known_updates()?),
            unfinished: Mutex::new(store.unfinished_updates()?),
            is_owed: Notify::new(),
        })
    }

    fn take_turn(&self, doing: Doing) -> Result<Turn<'_>, Doing> {
        let mut in_the_way = None;

        self.turn.send_if_modified(|turn| {
            in_the_way.clone_from(turn);

            if in_the_way.is_none() {
                *turn = Some(doing);
            }

            in_the_way.is_none()
        });

        match in_the_way {
            Some(other) => Err(other),
            None => Ok(Turn(self)),
        }
    }

    async fn wait_for_turn(&self, doing: Doing) -> Turn<'_> {
        loop {
            if let Ok(turn) = self.take_turn(doing.clone()) {
                return turn;
            }

            self.until_nobody_has_the_turn().await;
        }
    }

    async fn take_turn_when_asked(&self, doing: Doing) -> Result<Turn<'_>, UpdateError> {
        loop {
            match self.take_turn(doing.clone()) {
                Ok(turn) => return Ok(turn),

                Err(other) if other.kind == Kind::ReadingUnasked => {
                    self.until_nobody_has_the_turn().await;
                }

                Err(other) => return Err(UpdateError::Busy(other.what)),
            }
        }
    }

    async fn until_nobody_has_the_turn(&self) {
        let _ = self.turn.subscribe().wait_for(Option::is_none).await;
    }

    pub(crate) fn refuse_while_something_changes(&self) -> Result<(), UpdateError> {
        match &*self.turn.borrow() {
            Some(doing) if doing.kind == Kind::Changing => {
                Err(UpdateError::Busy(doing.what.clone()))
            }

            _ => Ok(()),
        }
    }

    fn is_busy(&self) -> bool {
        self.turn
            .borrow()
            .as_ref()
            .is_some_and(|doing| doing.kind != Kind::ReadingUnasked)
    }

    fn known(&self, name: &str) -> KnownUpdate {
        self.known.lock().get(name).cloned().unwrap_or_default()
    }

    fn unfinished(&self, name: &str) -> Option<UnfinishedUpdate> {
        self.unfinished.lock().get(name).cloned()
    }

    fn unfinished_ones(&self) -> BTreeMap<String, UnfinishedUpdate> {
        self.unfinished.lock().clone()
    }

    fn cut_short(&self) -> BTreeMap<String, UnfinishedUpdate> {
        if self.refuse_while_something_changes().is_ok() {
            self.unfinished_ones()
        } else {
            BTreeMap::new()
        }
    }
}

fn changing(what: impl Into<String>) -> Doing {
    Doing {
        what: what.into(),
        kind: Kind::Changing,
    }
}

fn reading(what: impl Into<String>) -> Doing {
    Doing {
        what: what.into(),
        kind: Kind::Reading,
    }
}

fn reading_unasked(what: impl Into<String>) -> Doing {
    Doing {
        what: what.into(),
        kind: Kind::ReadingUnasked,
    }
}

async fn keep_known(app: &App, name: &str, known: KnownUpdate) -> Result<(), ApiError> {
    app.updates()
        .known
        .lock()
        .insert(name.to_owned(), known.clone());

    let name = name.to_owned();

    app.store()
        .write(move |store| Ok(store.keep_known_update(&name, &known)?))
        .await
}

async fn keep_unfinished(app: &App, name: &str, update: UnfinishedUpdate) -> Result<(), ApiError> {
    let row = (name.to_owned(), update.clone());

    app.store()
        .write(move |store| Ok(store.keep_unfinished_update(&row.0, &row.1)?))
        .await?;
    app.updates()
        .unfinished
        .lock()
        .insert(name.to_owned(), update);

    Ok(())
}

async fn settle(app: &App, name: &str, known: KnownUpdate) -> Result<(), ApiError> {
    let row = (name.to_owned(), known.clone());

    app.store()
        .write(move |store| Ok(store.settle_update(&row.0, &row.1)?))
        .await?;
    app.updates().known.lock().insert(name.to_owned(), known);
    app.updates().unfinished.lock().remove(name);

    Ok(())
}

fn as_seen(seen: &impl Serialize) -> serde_json::Value {
    serde_json::to_value(seen).unwrap_or_default()
}
