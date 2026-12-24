use std::mem;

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
    EndTheTrial,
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

#[derive(Default)]
pub(super) struct Drafts {
    open: Option<Draft>,
    left: Option<Draft>,
    on_its_way: Option<OnItsWay>,
    on_trial: Option<String>,
}

pub(super) struct Answered {
    pub callers: Vec<CameraWaits>,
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
            .is_some_and(|way| way.sent == Sent::Keeping);
        let is_asked_for = self
            .open
            .as_ref()
            .and_then(|draft| draft.finish.as_ref())
            .is_some_and(|(finish, _)| *finish == Finish::Keep);

        is_sent || is_asked_for
    }

    pub fn over(&self, uid: &str, kept: &CameraSettings) -> CameraSettings {
        match &self.open {
            Some(draft) if draft.uid == uid => self.changed(draft, kept),
            _ => kept.clone(),
        }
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

        self.forget_what_is_being_tried();

        if matches!(draft.finish, Some((Finish::Keep, _))) {
            self.left = Some(draft);
            return Vec::new();
        }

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
        if self.open.is_some() && finish == Finish::TakeBack {
            self.forget_what_is_being_tried();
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

    pub fn next_errand<'a>(
        &mut self,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> Option<CameraErrand> {
        if self.on_its_way.is_some() {
            return None;
        }

        if let Some(mut draft) = self.left.take() {
            return self.keep(&mut draft, kept);
        }

        if self.on_trial.is_some() && self.on_trial.as_deref() != self.uid() {
            return Some(self.end_the_trial(Vec::new()));
        }

        let mut draft = self.open.take()?;

        let errand = match draft.finish.take() {
            Some((Finish::TakeBack, callers)) => Some(self.end_the_trial(callers)),

            Some(keeping) => {
                draft.finish = Some(keeping);
                self.keep(&mut draft, kept)
            }

            None if !draft.next.is_empty() => self.try_out(&mut draft, kept),
            None => None,
        };

        self.open = Some(draft);
        errand
    }

    pub fn answered(&mut self, was_done: bool) -> Answered {
        let Some(way) = self.on_its_way.take() else {
            return Answered {
                callers: Vec::new(),
                touched_the_device: false,
            };
        };

        let touched_the_device = way.changes.iter().any(CameraChange::is_of_the_device);
        let draft = self
            .open
            .as_mut()
            .filter(|draft| Some(&draft.uid) == way.uid.as_ref());

        match (way.sent, draft) {
            (Sent::Trial, draft) if was_done => {
                self.on_trial = way.uid;

                if let Some(draft) = draft {
                    for change in way.changes {
                        change::add(&mut draft.accepted, change);
                    }
                }
            }

            (Sent::Keeping, Some(draft)) if !was_done => draft.accepted = way.changes,
            (Sent::Keeping, _) if was_done => self.on_trial = None,
            _ => {}
        }

        Answered {
            callers: way.callers,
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

        if let Some(mut draft) = self.left.take() {
            callers.extend(draft.take_everything());
        }

        callers
    }

    fn forget_what_is_being_tried(&mut self) {
        if let Some(way) = &mut self.on_its_way
            && way.sent == Sent::Trial
        {
            way.changes.clear();
        }
    }

    fn changed(&self, draft: &Draft, kept: &CameraSettings) -> CameraSettings {
        let mut settings = kept.clone();
        let sent = self
            .on_its_way
            .iter()
            .filter(|way| way.uid.as_ref() == Some(&draft.uid))
            .flat_map(|way| &way.changes);

        for change in draft.accepted.iter().chain(sent).chain(&draft.next) {
            change.apply(&mut settings);
        }

        settings
    }

    fn try_out<'a>(
        &mut self,
        draft: &mut Draft,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> Option<CameraErrand> {
        let settings = self.changed(draft, kept(&draft.uid)?);

        self.on_its_way = Some(OnItsWay {
            sent: Sent::Trial,
            uid: Some(draft.uid.clone()),
            changes: mem::take(&mut draft.next),
            callers: mem::take(&mut draft.callers),
        });

        Some(CameraErrand::Try {
            uid: draft.uid.clone(),
            settings: Box::new(settings),
        })
    }

    fn keep<'a>(
        &mut self,
        draft: &mut Draft,
        kept: impl Fn(&str) -> Option<&'a CameraSettings>,
    ) -> Option<CameraErrand> {
        let settings = self.changed(draft, kept(&draft.uid)?);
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

        Some(CameraErrand::Keep {
            uid: draft.uid.clone(),
            settings: Box::new(settings),
        })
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
