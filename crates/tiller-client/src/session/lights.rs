use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        lights::{
            ApplyScene, DeleteScene, EndPreview, ForgetStrip, GetLights, LightsStatus,
            PreviewLights, ReleaseLights, SaveStrip, SetLights,
        },
        printer::Acknowledged,
    },
    lights::StripSettings,
};

use super::{
    Phase, Session, TILLER,
    pending::{Pending, Step},
    reply_to,
    turns::{Subject, Waiting, check_again},
};
use crate::{
    CallError, CallId, CarriedLightsDraft, Lights, LightsDeed, LightsEdit, LightsReason,
    LightsSubject, Question, SessionError, Ticket, Topic,
    lights::{DraftToKeep, Keeping, LightsWork, TrialErrand},
    reply::Reply,
    ticket::{Settle, issue},
};

const DONE: &str = "ok";

impl Session {
    pub fn lights(&self) -> &Lights {
        &self.lights
    }

    pub fn carried_lights_draft(&self) -> Option<CarriedLightsDraft> {
        self.lights.carried_draft()
    }

    pub fn take_up_the_lights_draft(&mut self, draft: CarriedLightsDraft) {
        self.change_lights(|lights| lights.take_up(draft));
    }

    pub fn read_lights(&mut self) {
        self.change_lights(Lights::want);
        self.read_the_lights();
    }

    pub fn read_lights_again(&mut self) {
        self.change_lights(Lights::try_again);
        self.read_the_lights();
    }

    pub fn look_at_the_lights_again(&mut self) {
        self.change_lights(Lights::look_again);
        self.read_the_lights();
    }

    pub fn open_the_lights(&mut self, subject: &LightsSubject) {
        self.change_lights(|lights| lights.open(subject));
        self.show_what_is_previewed();
    }

    pub fn edit_the_lights(&mut self, edit: LightsEdit) {
        self.change_lights(|lights| lights.change(edit));
        self.show_what_is_previewed();
    }

    pub fn close_the_lights(&mut self) {
        self.change_lights(Lights::close);
        self.show_what_is_previewed();
    }

    pub fn leave_the_lights(&mut self) {
        self.change_lights(Lights::end_the_preview);
        self.show_what_is_previewed();
    }

    pub(super) fn change_lights<T>(&mut self, change: impl FnOnce(&mut Lights) -> T) -> T {
        let before = self.lights.revision();
        let result = change(&mut self.lights);

        if self.lights.revision() != before {
            self.changes.note(Topic::Lights);
        }

        result
    }

    pub(super) fn learn_whether_lights_are_served(&mut self) {
        let is_ours = self.has_component(TILLER);

        self.change_lights(|lights| lights.served_by(is_ours));
        self.read_the_lights();
    }

    pub(super) fn read_the_lights(&mut self) {
        if self.options.overview_only
            || self.server.is_none()
            || !matches!(self.phase, Phase::Waiting | Phase::Live)
        {
            return;
        }

        if self.lights.begins_to_read() {
            self.ask(&GetLights {}, Step::Lights);
        }
    }

    pub(super) fn took_the_lights(&mut self, answer: Result<Value, RpcError>) {
        let now = self.now;
        let reply = reply_to::<GetLights>(answer);

        self.change_lights(|lights| lights.took(reply, now));
        self.read_the_lights();
    }

    pub(super) fn heard_of_the_lights(&mut self, now: LightsStatus) {
        if !self.options.overview_only && self.lights.is_used() {
            self.change_lights(|lights| lights.heard_of(now));
            self.read_the_lights();
        }
    }

    pub(super) fn look_whether_the_preview_lasts(&mut self) {
        let now = self.now;

        if self.lights.look_at_what_has_settled(now) {
            self.read_the_lights();
        }
    }

    pub(super) fn work_on_the_lights(
        &mut self,
        deed: LightsDeed,
        agreed_to: Option<Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        match deed {
            LightsDeed::Preview => {
                self.change_lights(Lights::preview);
                self.show_what_is_previewed();

                Ok(self.done_at_once(PreviewLights::METHOD))
            }

            LightsDeed::EndPreview => {
                self.leave_the_lights();

                Ok(self.done_at_once(EndPreview::METHOD))
            }

            LightsDeed::Keep => {
                let draft = self
                    .change_lights(Lights::keep)
                    .ok_or(SessionError::NotOffered(LightsReason::NothingOpen.into()))?;

                self.take_a_turn(LightsWork::Keep(draft), agreed_to)
            }

            deed => self.take_a_turn(LightsWork::Deed(deed), agreed_to),
        }
    }

    fn take_a_turn(
        &mut self,
        work: LightsWork,
        agreed_to: Option<Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        self.leave_the_lights();

        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), method_of(&work));

        let waiting = Waiting::Lights {
            work,
            agreed_to,
            ticket: id,
            caller,
        };

        if let Some(Waiting::Lights {
            work,
            ticket: id,
            caller,
            ..
        }) = self.turns.enter(Subject::Lights, waiting)
            && let Err((problem, _)) = self.send_to_the_lights(&work, id, caller)
        {
            self.turns.finish(&Subject::Lights);
            self.was_not_kept(&work);
            return Err(problem);
        }

        Ok(ticket)
    }

    pub(super) fn send_waiting_to_the_lights(
        &mut self,
        work: &LightsWork,
        agreed_to: Option<&Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        if let Err(refusal) = check_again(work.offer(self), agreed_to) {
            self.was_not_kept(work);
            self.settle(ticket, caller, Err(CallError::Refused(refusal)));
            return false;
        }

        self.leave_the_lights();

        if let Err((problem, caller)) = self.send_to_the_lights(work, ticket, caller) {
            self.was_not_kept(work);
            self.settle(
                ticket,
                caller,
                Err(CallError::Refused(RpcError {
                    code: ErrorCode::INTERNAL,
                    message: problem.to_string(),
                })),
            );
            return false;
        }

        true
    }

    fn was_not_kept(&mut self, work: &LightsWork) {
        if let LightsWork::Keep(draft) = work {
            self.change_lights(|lights| lights.was_kept(draft.number(), false));
        }
    }

    fn send_to_the_lights(
        &mut self,
        work: &LightsWork,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> Result<(), (SessionError, Box<dyn Settle>)> {
        let sent = match work {
            LightsWork::Deed(deed) => self.send_a_deed(deed),
            LightsWork::Keep(draft) => self.send_a_draft(draft),
        };

        let number = match sent {
            Ok(number) => number,
            Err(problem) => return Err((problem, caller)),
        };
        let draft = match work {
            LightsWork::Deed(_) => None,
            LightsWork::Keep(draft) => Some(draft.number()),
        };

        self.pending.insert(
            number,
            Pending::Lights {
                ticket,
                draft,
                caller,
            },
        );

        Ok(())
    }

    fn send_a_deed(&mut self, deed: &LightsDeed) -> Result<i64, SessionError> {
        match deed.clone() {
            LightsDeed::Turn { strip, is_on } => {
                let settings = self
                    .lights
                    .settings_of(&strip)
                    .cloned()
                    .ok_or(SessionError::NotOffered(LightsReason::Gone.into()))?;

                self.send(&SaveStrip {
                    strip,
                    settings: StripSettings {
                        is_used: is_on,
                        ..settings
                    },
                })
            }

            LightsDeed::Show { strip, part, look } => self.send(&SetLights { strip, part, look }),
            LightsDeed::FollowThePrint { strip, part } => self.send(&ReleaseLights { strip, part }),
            LightsDeed::Apply { scene } => self.send(&ApplyScene { name: scene }),
            LightsDeed::DeleteScene { scene } => self.send(&DeleteScene { name: scene }),
            LightsDeed::Forget { strip } => self.send(&ForgetStrip { strip }),

            LightsDeed::Preview | LightsDeed::EndPreview | LightsDeed::Keep => {
                return Err(SessionError::NotOffered(LightsReason::NothingOpen.into()));
            }
        }
        .map_err(SessionError::Unwritable)
    }

    fn send_a_draft(&mut self, draft: &DraftToKeep) -> Result<i64, SessionError> {
        let keeping = self
            .lights
            .status()
            .map(|status| draft.beside(status))
            .ok_or(SessionError::NotOffered(LightsReason::NotReadYet.into()))?;

        match keeping {
            Keeping::Strip(call) => self.send(&call),
            Keeping::Stages(call) => self.send(&call),
            Keeping::Scene(call) => self.send(&call),
        }
        .map_err(SessionError::Unwritable)
    }

    fn done_at_once(&mut self, method: &'static str) -> Ticket<Acknowledged> {
        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), method);

        self.settle(id, caller, Ok(DONE.into()));

        ticket
    }

    fn show_what_is_previewed(&mut self) {
        if !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        let Some(errand) = self.lights.next_preview() else {
            return;
        };

        let sent = match errand {
            TrialErrand::Show(call) => self.send(&*call),
            TrialErrand::End(strip) => self.send(&EndPreview { strip }),
        };

        match sent {
            Ok(id) => self.pending.insert(id, Pending::LightsPreview),

            Err(problem) => {
                let now = self.now;
                let words = problem.to_string();

                self.change_lights(|lights| lights.a_preview_was_answered(Some(&words), now));
            }
        }
    }

    pub(super) fn a_preview_was_answered(&mut self, answer: Result<Value, RpcError>) {
        let now = self.now;
        let reply = reply_to::<PreviewLights>(answer);

        self.change_lights(|lights| match reply {
            Reply::Told(status) => {
                lights.a_preview_was_answered(None, now);
                lights.heard_of_after_a_preview(status);
            }

            Reply::Failed(words) => lights.a_preview_was_answered(Some(&words), now),

            Reply::NotServed => {
                let words = LightsReason::NotServed.to_string();

                lights.a_preview_was_answered(Some(&words), now);
            }
        });
        self.show_what_is_previewed();
        self.read_the_lights();
    }

    pub(super) fn a_lights_deed_was_answered(
        &mut self,
        ticket: i64,
        draft: Option<u64>,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        if let Some(number) = draft {
            self.change_lights(|lights| lights.was_kept(number, answer.is_ok()));
        }

        let status = answer
            .as_ref()
            .ok()
            .and_then(|value| serde_json::from_value::<LightsStatus>(value.clone()).ok());

        self.change_lights(|lights| lights.a_deed_was_answered(status));
        self.settle(
            ticket,
            caller,
            answer.map(|_| DONE.into()).map_err(CallError::Refused),
        );
        self.finish_a_turn(&Subject::Lights);
        self.read_the_lights();
    }
}

fn method_of(work: &LightsWork) -> &'static str {
    match work {
        LightsWork::Keep(draft) => draft.method(),

        LightsWork::Deed(deed) => match deed {
            LightsDeed::Turn { .. } | LightsDeed::Keep => SaveStrip::METHOD,
            LightsDeed::Show { .. } => SetLights::METHOD,
            LightsDeed::FollowThePrint { .. } => ReleaseLights::METHOD,
            LightsDeed::Apply { .. } => ApplyScene::METHOD,
            LightsDeed::DeleteScene { .. } => DeleteScene::METHOD,
            LightsDeed::Forget { .. } => ForgetStrip::METHOD,
            LightsDeed::Preview => PreviewLights::METHOD,
            LightsDeed::EndPreview => EndPreview::METHOD,
        },
    }
}
