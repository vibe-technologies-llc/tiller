use std::time::Duration;

use tiller_protocol::{
    Call as _,
    calls::lights::{LightsStatus, SaveLooks, SaveScene, SaveStrip},
    lights::StripSettings,
};

use super::{
    LightsEdit, LightsReason, LightsSubject,
    draft::{Draft, Edited, Keeping},
    trial::{Trial, TrialEnd, TrialErrand},
    words::strip_called,
};
use crate::{reading_look::ReadingLook, reply::Reply};

pub(crate) struct DraftToKeep(Box<Draft>);

#[derive(Clone, Debug)]
pub struct CarriedLightsDraft(Box<Draft>);

#[derive(Default)]
pub struct Lights {
    is_used: bool,
    is_served: Option<bool>,
    status: Option<LightsStatus>,
    problem: Option<String>,
    look: ReadingLook,
    draft: Option<Draft>,
    trial: Trial,
    answers_before_the_reading: u64,
    deeds_answered: u64,
    deeds_before_the_reading: u64,
    deeds_before_the_errand: u64,
    drafts_opened: u64,
    revision: u64,
}

impl Lights {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn has_strips(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| !status.strips.is_empty())
    }

    pub(crate) fn status(&self) -> Option<&LightsStatus> {
        self.status.as_ref()
    }

    pub(crate) fn settings_of(&self, strip: &str) -> Option<&StripSettings> {
        self.status()
            .and_then(|status| strip_called(status, strip))
            .map(|strip| &strip.settings)
    }

    pub(super) fn is_served(&self) -> Option<bool> {
        self.is_served
    }

    pub(super) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub(super) fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    pub(super) fn trial(&self) -> &Trial {
        &self.trial
    }

    pub(super) fn trial_end(&self) -> Option<&TrialEnd> {
        self.trial.ended()
    }

    pub(crate) fn carried_draft(&self) -> Option<CarriedLightsDraft> {
        self.draft
            .as_ref()
            .map(|draft| CarriedLightsDraft(Box::new(draft.clone())))
    }

    pub(crate) fn take_up(&mut self, carried: CarriedLightsDraft) {
        if self.draft.is_some() {
            return;
        }

        let mut draft = *carried.0;

        draft.is_being_kept = false;
        self.drafts_opened = self.drafts_opened.max(draft.number);
        self.draft = Some(draft);
        self.changed();
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
    }

    pub(crate) fn served_by(&mut self, is_ours: bool) {
        if !is_ours {
            self.is_not_served();
        } else if self.is_served == Some(false) {
            self.is_served = None;
            self.look.again();
            self.changed();
        }
    }

    pub(crate) fn look_again(&mut self) {
        self.look.again();
    }

    pub(crate) fn try_again(&mut self) {
        if self.problem.take().is_some() {
            self.changed();
        }

        self.look.again();
    }

    pub(crate) fn begins_to_read(&mut self) -> bool {
        let begins = self.is_used && self.is_served != Some(false) && self.look.begin();

        if begins {
            self.answers_before_the_reading = self.trial.answers();
            self.deeds_before_the_reading = self.deeds_answered;
        }

        begins
    }

    pub(crate) fn lost(&mut self) {
        self.is_served = None;
        self.look = ReadingLook::Due;
        self.trial.lost();

        if let Some(draft) = &mut self.draft {
            draft.is_being_kept = false;
        }

        self.changed();
    }

    pub(crate) fn took(&mut self, reply: Reply<LightsStatus>, now: Duration) {
        self.look.end();

        match reply {
            Reply::Told(status) => {
                self.is_served = Some(true);
                self.problem = None;

                if self.deeds_before_the_reading != self.deeds_answered {
                    self.look.again();
                    return;
                }

                if self.answers_before_the_reading == self.trial.answers()
                    && self.trial.believe(&status, now)
                {
                    self.changed();
                }

                self.hold(status);
            }

            Reply::NotServed => self.is_not_served(),

            Reply::Failed(words) => {
                self.problem = Some(words);
                self.changed();
            }
        }
    }

    pub(crate) fn a_deed_was_answered(&mut self, status: Option<LightsStatus>) {
        self.deeds_answered += 1;

        match status {
            Some(status) => self.heard_of(status),
            None => self.look.again(),
        }
    }

    pub(crate) fn heard_of_after_a_preview(&mut self, status: LightsStatus) {
        if self.deeds_before_the_errand == self.deeds_answered {
            self.heard_of(status);
        } else {
            self.look.again();
        }
    }

    pub(crate) fn heard_of(&mut self, status: LightsStatus) {
        if self.trial.doubts(&status) {
            self.look.again();
        }

        self.hold(status);
    }

    fn hold(&mut self, status: LightsStatus) {
        if self.status.as_ref() != Some(&status) {
            self.status = Some(status);
            self.changed();
        }
    }

    fn is_not_served(&mut self) {
        if self.is_served != Some(false) {
            self.is_served = Some(false);
            self.status = None;
            self.draft = None;
            self.trial = Trial::default();
            self.changed();
        }
    }

    pub(crate) fn open(&mut self, subject: &LightsSubject) {
        let number = self.drafts_opened + 1;
        let draft = self
            .status
            .as_ref()
            .and_then(|status| Draft::of(subject, status, number));

        if draft.is_some() {
            self.trial.stop();
            self.draft = draft;
            self.drafts_opened = number;
            self.changed();
        }
    }

    pub(crate) fn close(&mut self) {
        self.trial.stop();
        self.draft = None;
        self.changed();
    }

    pub(crate) fn end_the_preview(&mut self) {
        self.trial.stop();
        self.changed();
    }

    pub(crate) fn change(&mut self, edit: LightsEdit) {
        let Some((draft, status)) = self
            .draft
            .as_mut()
            .filter(|draft| !draft.is_being_kept)
            .zip(self.status.as_ref())
        else {
            return;
        };

        draft.change(edit, status);

        if self.trial.is_wanted() && draft.picture_is_unfit().is_none() {
            self.trial.follow(draft.previews(status));
        }

        self.changed();
    }

    pub(crate) fn preview(&mut self) {
        if let Some((draft, status)) = self.draft.as_ref().zip(self.status.as_ref()) {
            self.trial.follow(draft.previews(status));
            self.changed();
        }
    }

    pub(super) fn refuses_a_preview(&self) -> Option<LightsReason> {
        let Some((draft, status)) = self.draft.as_ref().zip(self.status.as_ref()) else {
            return Some(LightsReason::NothingOpen);
        };

        if draft.is_being_kept {
            return Some(LightsReason::BeingKept);
        }

        draft.picture_is_unfit().or_else(|| {
            draft
                .previews(status)
                .is_empty()
                .then_some(LightsReason::NowhereToPreview)
        })
    }

    pub(super) fn refuses_to_keep(&self) -> Option<LightsReason> {
        let Some(draft) = &self.draft else {
            return Some(LightsReason::NothingOpen);
        };

        if draft.is_being_kept {
            return Some(LightsReason::BeingKept);
        }

        draft.unfit().or_else(|| {
            let is_new = matches!(
                draft.edited,
                Edited::Scene {
                    instead_of: None,
                    ..
                }
            );

            (!is_new && !draft.is_changed()).then_some(LightsReason::NothingChanged)
        })
    }

    pub(crate) fn keep(&mut self) -> Option<DraftToKeep> {
        let draft = self.draft.as_mut()?;

        let to_keep = DraftToKeep(Box::new(draft.clone()));

        draft.is_being_kept = true;
        self.trial.stop();
        self.changed();

        Some(to_keep)
    }

    pub(crate) fn was_kept(&mut self, number: u64, is_kept: bool) {
        let Some(draft) = self.draft.as_mut().filter(|draft| draft.number == number) else {
            return;
        };

        draft.is_being_kept = false;

        if is_kept {
            self.draft = None;
        }

        self.changed();
    }

    pub(crate) fn next_preview(&mut self) -> Option<TrialErrand> {
        let errand = self.trial.next_errand();

        if errand.is_some() {
            self.deeds_before_the_errand = self.deeds_answered;
        }

        errand
    }

    pub(crate) fn a_preview_was_answered(&mut self, refusal: Option<&str>, now: Duration) {
        self.trial.was_answered(refusal, now);
        self.changed();
    }

    pub(crate) fn next_look(&self) -> Option<Duration> {
        self.trial.next_look()
    }

    pub(crate) fn look_at_what_has_settled(&mut self, now: Duration) -> bool {
        let is_time = self.trial.is_time_to_look(now);

        if is_time {
            self.look.again();
        }

        is_time
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}

impl DraftToKeep {
    pub fn number(&self) -> u64 {
        self.0.number
    }

    pub fn method(&self) -> &'static str {
        match self.0.edited {
            Edited::Strip { .. } => SaveStrip::METHOD,
            Edited::Stages { .. } => SaveLooks::METHOD,
            Edited::Scene { .. } => SaveScene::METHOD,
        }
    }

    pub fn beside(&self, status: &LightsStatus) -> Keeping {
        self.0.keeping(status)
    }

    pub(super) fn refused(&self, status: &LightsStatus) -> Option<LightsReason> {
        self.0
            .is_of_a_strip_gone_from(status)
            .then_some(LightsReason::Gone)
    }
}
