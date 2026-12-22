use std::{collections::BTreeMap, sync::Arc};

use serde::Serialize;
use tiller_protocol::{StatusTree, calls::printer::ObjectStatus, objects::WEBHOOKS};

use crate::{
    calls::{Calls, Step},
    changes::{changed, gone},
    message::{Template, Update},
    selection::{Reach, Selection},
    snapshot::Snapshot,
    subscription::Slot,
};

#[derive(Clone, Copy, Debug, Default)]
enum Stage {
    #[default]
    Away,
    Listing(Reach),
    Following(Reach),
}

#[derive(Debug)]
struct Subscriber {
    selection: Selection,
    slot: Arc<Slot>,
    has_initial: bool,
}

#[derive(Debug, Serialize)]
struct Subscribe<'a> {
    objects: &'a Selection,
    response_template: Template,
}

#[derive(Debug, Default)]
pub struct Board {
    stage: Stage,
    last_id: u64,
    subscribers: BTreeMap<u64, Subscriber>,
    asked: Option<Selection>,
    held: Option<Selection>,
    before_hang_up: StatusTree,
}

impl Board {
    pub fn begin(&mut self, reach: Reach, calls: &Calls) {
        self.stage = Stage::Listing(reach);
        self.held = None;
        self.asked = None;

        calls.ask(Step::ListEndpoints, "list_endpoints", &NoParams {});
    }

    pub fn has_listed(&mut self, calls: &Calls) {
        if let Stage::Listing(reach) = self.stage {
            self.stage = Stage::Following(reach);
        }

        self.refresh(calls);
    }

    pub fn hang_up(&mut self, last: StatusTree) {
        self.stage = Stage::Away;
        self.asked = None;
        self.held = None;
        self.before_hang_up.merge(last);

        self.serve_initials(&Snapshot::default());
    }

    pub fn add(
        &mut self,
        selection: Selection,
        slot: Arc<Slot>,
        snapshot: &Snapshot,
        calls: &Calls,
    ) -> u64 {
        self.last_id += 1;
        self.subscribers.insert(
            self.last_id,
            Subscriber {
                selection,
                slot,
                has_initial: false,
            },
        );

        self.serve_initials(snapshot);
        self.refresh(calls);
        self.last_id
    }

    pub fn remove(&mut self, id: u64, calls: &Calls) {
        self.subscribers.remove(&id);
        self.refresh(calls);
    }

    pub fn becomes_ready_with(&self, status: &StatusTree) -> bool {
        matches!(self.stage, Stage::Following(Reach::BeforeReady))
            && status
                .raw(WEBHOOKS)
                .and_then(|webhooks| webhooks.get("state"))
                .is_some_and(|state| state == "ready")
    }

    pub fn reach(&self) -> Reach {
        match self.stage {
            Stage::Away => Reach::BeforeReady,
            Stage::Listing(reach) | Stage::Following(reach) => reach,
        }
    }

    pub fn is_subscribing(&self) -> bool {
        self.asked.is_some()
    }

    pub fn has_subscribed(&mut self) {
        self.held = self.asked.take();
    }

    pub fn changes_between(&mut self, known: &StatusTree, current: &StatusTree) -> StatusTree {
        let mut changes = gone(known, current);

        if let Stage::Following(Reach::Everything) = self.stage {
            let before = std::mem::take(&mut self.before_hang_up);

            changes.merge(gone(&before, current));
        }

        changes.merge(changed(known, current));
        changes
    }

    pub fn deliver(&self, eventtime: f64, changes: &StatusTree) {
        for subscriber in self.subscribers.values() {
            if !subscriber.has_initial {
                continue;
            }

            let status = subscriber.selection.pick_from(changes);

            if !status.is_empty() {
                subscriber.slot.put(ObjectStatus { eventtime, status });
            }
        }
    }

    pub fn serve_initials(&mut self, snapshot: &Snapshot) {
        let (stage, asked, held) = (self.stage, self.asked.as_ref(), self.held.as_ref());

        let is_known = |selection: &Selection| match stage {
            Stage::Away => true,
            Stage::Listing(_) => false,

            Stage::Following(reach) => {
                let selection = selection.within(reach);

                held.is_some_and(|held| held.covers(&selection))
                    && asked.is_none_or(|asked| asked.covers(&selection))
            }
        };

        for subscriber in self.subscribers.values_mut() {
            if !subscriber.has_initial && is_known(&subscriber.selection) {
                subscriber.has_initial = true;
                subscriber.slot.put(ObjectStatus {
                    eventtime: snapshot.eventtime,
                    status: subscriber.selection.answer_from(&snapshot.status),
                });
            }
        }
    }

    pub fn refresh(&mut self, calls: &Calls) {
        let Stage::Following(reach) = self.stage else {
            return;
        };

        if self.asked.is_some() {
            return;
        }

        let wanted = self.union().within(reach);

        if self.held.as_ref() == Some(&wanted) {
            return;
        }

        calls.ask(
            Step::Subscribe,
            "objects/subscribe",
            &Subscribe {
                objects: &wanted,
                response_template: Template {
                    update: Update::Status,
                },
            },
        );
        self.asked = Some(wanted);
    }

    fn union(&self) -> Selection {
        let mut union = Selection::everything_about(WEBHOOKS);

        for subscriber in self.subscribers.values() {
            union.add(&subscriber.selection);
        }

        union
    }
}

#[derive(Debug, Serialize)]
pub struct NoParams {}
