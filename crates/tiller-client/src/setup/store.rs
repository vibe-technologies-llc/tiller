use std::sync::Arc;

use serde_json::Value;
use tiller_protocol::calls::{
    database::{GetItem, ItemKey},
    files::FileChange,
    macros::{LookAtMacros, MacroSetup, MacrosSetUp, SetupStep},
};

use super::{NAMESPACE, PUT_ASIDE};
use crate::reply::Reply;

const CONFIG: &str = "config";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Look,
    Aside,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unread,
    Read,
    Stale,
    Absent,
    Failed(String),
}

#[derive(Clone, Copy, Debug)]
struct Awaited {
    is_outdated: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Look {
    #[default]
    Due,
    UnderWay,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Outcome {
    pub is_done: bool,
    pub words: String,
    pub copies: Vec<String>,
}

#[derive(Debug, Default)]
pub struct KlipperSetup {
    is_used: bool,
    stage: Stage,
    awaited: Option<Awaited>,
    shown: Option<Arc<MacroSetup>>,
    ticked: Option<Vec<SetupStep>>,
    is_behind_the_ticks: bool,
    outcome: Option<Outcome>,
    is_put_aside: Option<bool>,
    look_at_the_aside: Look,
    revision: u64,
}

impl KlipperSetup {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn is_being_worked_out(&self) -> bool {
        self.is_behind_the_ticks
    }

    pub fn notes(&self) -> &[String] {
        self.shown().map_or(&[], |shown| &shown.notes)
    }

    pub(super) fn shown(&self) -> Option<&MacroSetup> {
        self.shown
            .as_deref()
            .filter(|_| matches!(self.stage, Stage::Read | Stage::Stale))
    }

    pub(super) fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub(super) fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub(super) fn is_put_aside(&self) -> Option<bool> {
        self.is_put_aside
    }

    pub(super) fn is_ticked(&self, step: &SetupStep) -> bool {
        match (&self.ticked, self.shown()) {
            (Some(ticked), _) => ticked.contains(step),
            (None, Some(shown)) => chosen_in(shown).contains(step),
            (None, None) => false,
        }
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
        self.look_again();
    }

    pub(crate) fn look_again(&mut self) {
        if self.look_at_the_aside == Look::Done {
            self.look_at_the_aside = Look::Due;
        }

        self.outdate_what_is_shown();
    }

    pub(crate) fn klipper_answers_anew(&mut self) {
        if self.outcome.take().is_some() {
            self.revision += 1;
        }

        self.look_again();
    }

    pub(crate) fn try_again(&mut self) {
        if matches!(self.stage, Stage::Absent | Stage::Failed(_)) {
            self.stage = Stage::Unread;
            self.revision += 1;
        }
    }

    pub(crate) fn lost(&mut self) {
        let before = self.stage.clone();

        self.stage = if self.shown().is_some() {
            Stage::Stale
        } else {
            Stage::Unread
        };
        self.awaited = None;
        self.look_at_the_aside = Look::Due;

        if self.stage != before {
            self.revision += 1;
        }
    }

    pub(crate) fn is_not_served(&mut self) {
        if self.stage != Stage::Absent {
            self.stage = Stage::Absent;
            self.shown = None;
            self.revision += 1;
        }
    }

    pub(crate) fn follow_a_file(&mut self, change: &FileChange) {
        let is_about_the_configuration = change.item.root == CONFIG
            || change
                .source_item
                .as_ref()
                .is_some_and(|source| source.root == CONFIG);

        if is_about_the_configuration {
            self.outdate_what_is_shown();
        }
    }

    pub(crate) fn tick(&mut self, step: &SetupStep, is_on: bool) {
        let Some(shown) = self.shown() else {
            return;
        };

        let mut ticked = self.ticked.clone().unwrap_or_else(|| chosen_in(shown));

        ticked.retain(|other| other != step);
        ticked.extend(is_on.then(|| step.clone()));

        self.ticked = Some(ticked);
        self.is_behind_the_ticks = true;
        self.outcome = None;
        self.revision += 1;
        self.outdate_what_is_shown();
    }

    pub(crate) fn next_reading(&mut self) -> Option<Reading> {
        if self.awaited.is_none() && matches!(self.stage, Stage::Unread | Stage::Stale) {
            self.awaited = Some(Awaited { is_outdated: false });

            return Some(Reading::Look);
        }

        if self.look_at_the_aside == Look::Due && self.shown().is_some() {
            self.look_at_the_aside = Look::UnderWay;

            return Some(Reading::Aside);
        }

        None
    }

    pub(crate) fn call_to_look(&self) -> LookAtMacros {
        LookAtMacros {
            steps: self.ticked.clone(),
        }
    }

    pub(crate) fn call_for_the_aside() -> GetItem {
        GetItem {
            namespace: NAMESPACE.to_owned(),
            key: Some(ItemKey::Listed(vec![PUT_ASIDE.to_owned()])),
        }
    }

    pub(crate) fn took_the_look(&mut self, reply: Reply<MacroSetup>) {
        let Some(awaited) = self.awaited.take() else {
            return;
        };

        let is_outdated = awaited.is_outdated;

        if is_outdated && self.shown().is_some() {
            self.stage = Stage::Stale;
            return;
        }

        match reply {
            Reply::Told(setup) => {
                if self.ticked.is_some() {
                    self.ticked = Some(chosen_in(&setup));
                }

                self.show(setup);

                if is_outdated {
                    self.stage = Stage::Stale;
                }
            }

            Reply::NotServed => self.is_not_served(),

            Reply::Failed(words) => {
                self.stage = Stage::Failed(words);
                self.revision += 1;
            }
        }
    }

    pub(crate) fn took_the_aside(&mut self, reply: Reply<Value>) {
        let found = match reply {
            Reply::Told(kept) => Some(kept == Value::Bool(true)),
            Reply::NotServed => Some(false),
            Reply::Failed(_) => self.is_put_aside,
        };

        if self.look_at_the_aside == Look::UnderWay {
            self.look_at_the_aside = Look::Done;
        }

        if self.is_put_aside != found {
            self.is_put_aside = found;
            self.revision += 1;
        }
    }

    pub(crate) fn was_put_aside(&mut self) {
        self.is_put_aside = Some(true);
        self.look_at_the_aside = Look::Done;
        self.revision += 1;
    }

    pub(crate) fn was_carried_out(&mut self, told: MacrosSetUp) {
        self.ticked = (!told.is_done).then(|| chosen_in(&told.setup));
        self.outcome = Some(Outcome {
            is_done: told.is_done,
            words: told.words,
            copies: told.copies,
        });
        self.revision += 1;
        self.show(told.setup);
        self.outdate_what_is_on_its_way();
    }

    fn show(&mut self, setup: MacroSetup) {
        let is_news = self.is_behind_the_ticks || self.shown() != Some(&setup);

        self.stage = Stage::Read;
        self.is_behind_the_ticks = false;

        if is_news {
            self.shown = Some(Arc::new(setup));
            self.revision += 1;
        }
    }

    fn outdate_what_is_shown(&mut self) {
        if self.stage == Stage::Read {
            self.stage = Stage::Stale;
        }

        self.outdate_what_is_on_its_way();
    }

    fn outdate_what_is_on_its_way(&mut self) {
        if let Some(awaited) = &mut self.awaited {
            awaited.is_outdated = true;
        }
    }
}

pub(super) fn chosen_in(setup: &MacroSetup) -> Vec<SetupStep> {
    setup
        .steps
        .iter()
        .filter(|offered| offered.is_chosen)
        .map(|offered| offered.step.clone())
        .collect()
}
