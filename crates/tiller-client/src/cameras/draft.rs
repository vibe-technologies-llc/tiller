use std::{collections::VecDeque, mem};

use tiller_protocol::calls::cameras::CameraSettings;

use super::change::{self, CameraChange};
use crate::ticket::Settle;

pub struct CameraWaits {
    pub id: i64,
    pub caller: Box<dyn Settle>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CameraErrand {
    Try {
        uid: String,
        settings: Box<CameraSettings>,
    },
    Keep {
        uid: String,
        settings: Box<CameraSettings>,
    },
    Switch {
        uid: String,
        settings: Box<CameraSettings>,
    },
    Remove {
        uid: String,
    },
    EndTheTrial,
}

pub enum NextErrand {
    Send(CameraErrand),
    Refused(Vec<CameraWaits>),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Keep,
    TakeBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    Trial,
    Keeping,
    Switch,
    Remove,
    End,
}

struct OnItsWay {
    sent: Sent,
    uid: Option<String>,
    changes: Vec<CameraChange>,
    callers: Vec<CameraWaits>,
}

struct Draft {
    uid: String,
    accepted: Vec<CameraChange>,
    next: Vec<CameraChange>,
    callers: Vec<CameraWaits>,
    finish: Option<(Finish, Vec<CameraWaits>)>,
    was_lost: bool,
}

enum Queued {
    Keep(Draft),
    Switch {
        uid: String,
        is_on: bool,
        caller: CameraWaits,
    },
    Remove {
        uid: String,
        caller: CameraWaits,
    },
}

#[derive(Default)]
pub(super) struct Drafts {
    open: Option<Draft>,
    queued: VecDeque<Queued>,
    on_its_way: Option<OnItsWay>,
    on_trial: Option<String>,
}

pub(super) struct Answered {
    pub callers: Vec<CameraWaits>,
    pub removed: Option<String>,
    pub refreshes_list: bool,
    pub touched_the_device: bool,
}

impl Draft {
    fn of(uid: &str) -> Self {
        Self {
            uid: uid.to_owned(),
            accepted: Vec::new(),
            next: Vec::new(),
            callers: Vec::new(),
            finish: None,
            was_lost: false,
        }
    }

    fn take_everything(&mut self) -> Vec<CameraWaits> {
        let finishing = self.finish.take().map_or_default(|(_, callers)| callers);

        self.accepted.clear();
        self.next.clear();

        mem::take(&mut self.callers)
            .into_iter()
            .chain(finishing)
            .collect()
    }
}

impl Drafts {
    pub fn uid(&self) -> Option<&str> {
        self.open.as_ref().map(|draft| draft.uid.as_str())
    }

    pub fn was_lost(&self) -> bool {
        self.open.as_ref().is_some_and(|draft| draft.was_lost)
    }

    pub fn is_being_kept(&self) -> bool {
        let is_sent = self
            .on_its_way
            .as_ref()
            .is_some_and(|way| way.sent == Sent::Keeping && way.uid.as_deref() == self.uid());
        let is_asked_for = self
            .open
            .as_ref()
            .and_then(|draft| draft.finish.as_ref())
            .is_some_and(|(finish, _)| *finish == Finish::Keep);
        let is_queued = self.uid().is_some_and(|uid| self.has_queued_keep_for(uid));

        is_sent || is_asked_for || is_queued
    }

    pub fn over(&self, uid: &str, kept: &CameraSettings) -> CameraSettings {
        let Some(draft) = &self.open else {
            return kept.clone();
        };

        if draft.uid != uid {
            return kept.clone();
        }

        let mut settings = kept.clone();
        let mut sent_applied = false;
        let apply_sent = |settings: &mut CameraSettings| {
            if let Some(way) = &self.on_its_way
                && way.uid.as_deref() == Some(uid)
            {
                apply_all(&way.changes, settings);
            }
        };

        for item in &self.queued {
            if let Queued::Keep(queued) = item
                && queued.uid == uid
            {
                apply_all(&queued.accepted, &mut settings);

                if !sent_applied {
                    apply_sent(&mut settings);
                    sent_applied = true;
                }

                apply_all(&queued.next, &mut settings);
            }
        }

        apply_all(&draft.accepted, &mut settings);

        if !sent_applied {
            apply_sent(&mut settings);
        }

        apply_all(&draft.next, &mut settings);
        settings
    }

    pub fn open(&mut self, uid: &str) -> Vec<CameraWaits> {
        if self.uid() == Some(uid) {
            return Vec::new();
        }

        let forgotten = self.leave();

        self.open = Some(Draft::of(uid));
        forgotten
    }

    pub fn leave(&mut self) -> Vec<CameraWaits> {
        let Some(mut draft) = self.open.take() else {
            return Vec::new();
        };

        if matches!(draft.finish, Some((Finish::Keep, _))) {
            self.queued.push_back(Queued::Keep(draft));
            return Vec::new();
        }

        self.forget_what_is_being_tried(&draft.uid);
        draft.take_everything()
    }

    pub fn add(&mut self, change: CameraChange, waiting: CameraWaits) -> Option<CameraWaits> {
        let Some(draft) = &mut self.open else {
            return Some(waiting);
        };

        draft.was_lost = false;
        change::add(&mut draft.next, change);
        draft.callers.push(waiting);
        None
    }

    pub fn finish(&mut self, finish: Finish, waiting: CameraWaits) -> Option<CameraWaits> {
        if finish == Finish::TakeBack
            && let Some(uid) = self.uid().map(str::to_owned)
        {
            self.forget_what_is_being_tried(&uid);
        }

        let Some(draft) = &mut self.open else {
            return Some(waiting);
        };
        let mut callers = vec![waiting];

        draft.was_lost = false;

        if finish == Finish::TakeBack {
            callers.extend(draft.take_everything());
        }

        draft
            .finish
            .get_or_insert_with(|| (finish, Vec::new()))
            .1
            .extend(callers);
        None
    }

    pub fn switch(&mut self, uid: String, is_on: bool, caller: CameraWaits) {
        self.queued.push_back(Queued::Switch { uid, is_on, caller });
    }

    pub fn remove(&mut self, uid: String, caller: CameraWaits) {
        if self.open.as_ref().is_some_and(|draft| {
            draft.uid == uid && matches!(draft.finish, Some((Finish::Keep, _)))
        }) && let Some(draft) = self.open.take()
        {
            self.queued.push_back(Queued::Keep(draft));
        }

        self.queued.push_back(Queued::Remove { uid, caller });
    }

    pub fn next_errand<'a>(
        &mut self,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> NextErrand {
        if self.on_its_way.is_some() {
            return NextErrand::None;
        }

        if let Some(queued) = self.queued.pop_front() {
            return match queued {
                Queued::Keep(mut draft) => self.keep(&mut draft, kept),

                Queued::Switch { uid, is_on, caller } => self.switch_now(uid, is_on, caller, kept),

                Queued::Remove { uid, caller } => NextErrand::Send(self.remove_now(uid, caller)),
            };
        }

        if self.on_trial.is_some() && self.on_trial.as_deref() != self.uid() {
            return NextErrand::Send(self.end_the_trial(Vec::new()));
        }

        let Some(mut draft) = self.open.take() else {
            return NextErrand::None;
        };

        let step = match draft.finish.take() {
            Some((Finish::TakeBack, callers)) => NextErrand::Send(self.end_the_trial(callers)),

            Some(keeping) => {
                draft.finish = Some(keeping);
                self.keep(&mut draft, kept)
            }

            None if !draft.next.is_empty() => self.try_out(&mut draft, kept),
            None => NextErrand::None,
        };

        self.open = Some(draft);
        step
    }

    pub fn answered(&mut self, was_done: bool) -> Answered {
        let Some(way) = self.on_its_way.take() else {
            return Answered {
                callers: Vec::new(),
                removed: None,
                refreshes_list: false,
                touched_the_device: false,
            };
        };

        let touched_the_device = way.changes.iter().any(CameraChange::is_of_the_device);

        match way.sent {
            Sent::Trial if was_done => {
                self.on_trial.clone_from(&way.uid);

                let target = self
                    .queued
                    .iter_mut()
                    .find_map(|item| match item {
                        Queued::Keep(draft) if Some(&draft.uid) == way.uid.as_ref() => Some(draft),
                        _ => None,
                    })
                    .or_else(|| {
                        self.open
                            .as_mut()
                            .filter(|draft| Some(&draft.uid) == way.uid.as_ref())
                    });

                if let Some(draft) = target {
                    for change in way.changes {
                        change::add(&mut draft.accepted, change);
                    }
                }
            }

            Sent::Keeping if was_done => self.on_trial = None,

            Sent::Keeping => {
                let has_queued = way
                    .uid
                    .as_deref()
                    .is_some_and(|uid| self.has_queued_keep_for(uid));

                if !has_queued
                    && let Some(draft) = self
                        .open
                        .as_mut()
                        .filter(|draft| Some(&draft.uid) == way.uid.as_ref())
                {
                    draft.accepted = way.changes;
                }
            }

            Sent::Remove if was_done => {
                if self.on_trial == way.uid {
                    self.on_trial = None;
                }
            }

            Sent::Trial | Sent::Switch | Sent::Remove | Sent::End => {}
        }

        Answered {
            callers: way.callers,
            removed: (way.sent == Sent::Remove && was_done)
                .then_some(way.uid)
                .flatten(),
            refreshes_list: matches!(way.sent, Sent::Switch | Sent::Remove),
            touched_the_device: touched_the_device || way.sent == Sent::End,
        }
    }

    pub fn lost(&mut self) -> Vec<CameraWaits> {
        let mut callers = self.on_its_way.take().map_or_default(|way| way.callers);

        self.on_trial = None;

        if let Some(draft) = &mut self.open {
            let had_changes =
                !draft.accepted.is_empty() || !draft.next.is_empty() || !callers.is_empty();

            draft.was_lost |= had_changes;
            callers.extend(draft.take_everything());
        }

        for queued in self.queued.drain(..) {
            match queued {
                Queued::Keep(mut draft) => callers.extend(draft.take_everything()),

                Queued::Switch { caller, .. } | Queued::Remove { caller, .. } => {
                    callers.push(caller);
                }
            }
        }

        callers
    }

    fn has_queued_keep_for(&self, uid: &str) -> bool {
        self.queued
            .iter()
            .any(|item| matches!(item, Queued::Keep(draft) if draft.uid == uid))
    }

    fn forget_what_is_being_tried(&mut self, uid: &str) {
        if !self.has_queued_keep_for(uid)
            && let Some(way) = &mut self.on_its_way
            && way.sent == Sent::Trial
            && way.uid.as_deref() == Some(uid)
        {
            way.changes.clear();
        }
    }

    fn changed(draft: &Draft, kept: &CameraSettings) -> CameraSettings {
        let mut settings = kept.clone();

        apply_all(&draft.accepted, &mut settings);
        apply_all(&draft.next, &mut settings);
        settings
    }

    fn try_out<'a>(
        &mut self,
        draft: &mut Draft,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> NextErrand {
        let Some(current) = kept(&draft.uid) else {
            return NextErrand::Refused(draft.take_everything());
        };

        let settings = Self::changed(draft, current);

        self.on_its_way = Some(OnItsWay {
            sent: Sent::Trial,
            uid: Some(draft.uid.clone()),
            changes: mem::take(&mut draft.next),
            callers: mem::take(&mut draft.callers),
        });

        NextErrand::Send(CameraErrand::Try {
            uid: draft.uid.clone(),
            settings: Box::new(settings),
        })
    }

    fn keep<'a>(
        &mut self,
        draft: &mut Draft,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> NextErrand {
        let Some(current) = kept(&draft.uid) else {
            return NextErrand::Refused(draft.take_everything());
        };

        let settings = Self::changed(draft, current);
        let mut changes = mem::take(&mut draft.accepted);

        for change in mem::take(&mut draft.next) {
            change::add(&mut changes, change);
        }

        self.on_its_way = Some(OnItsWay {
            sent: Sent::Keeping,
            uid: Some(draft.uid.clone()),
            changes,
            callers: draft.take_everything(),
        });

        NextErrand::Send(CameraErrand::Keep {
            uid: draft.uid.clone(),
            settings: Box::new(settings),
        })
    }

    fn switch_now<'a>(
        &mut self,
        uid: String,
        is_on: bool,
        caller: CameraWaits,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> NextErrand {
        let Some(current) = kept(&uid) else {
            return NextErrand::Refused(vec![caller]);
        };

        let mut settings = current.clone();

        settings.enabled = is_on;
        self.on_its_way = Some(OnItsWay {
            sent: Sent::Switch,
            uid: Some(uid.clone()),
            changes: Vec::new(),
            callers: vec![caller],
        });

        NextErrand::Send(CameraErrand::Switch {
            uid,
            settings: Box::new(settings),
        })
    }

    fn remove_now(&mut self, uid: String, caller: CameraWaits) -> CameraErrand {
        self.on_its_way = Some(OnItsWay {
            sent: Sent::Remove,
            uid: Some(uid.clone()),
            changes: Vec::new(),
            callers: vec![caller],
        });

        CameraErrand::Remove { uid }
    }

    fn end_the_trial(&mut self, callers: Vec<CameraWaits>) -> CameraErrand {
        self.on_trial = None;
        self.on_its_way = Some(OnItsWay {
            sent: Sent::End,
            uid: None,
            changes: Vec::new(),
            callers,
        });

        CameraErrand::EndTheTrial
    }
}

fn apply_all(changes: &[CameraChange], settings: &mut CameraSettings) {
    for change in changes {
        change.apply(settings);
    }
}
