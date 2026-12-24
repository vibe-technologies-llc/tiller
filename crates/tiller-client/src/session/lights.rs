use serde_json::Value;
use tiller_protocol::{
    Call, RpcError,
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
};
use crate::{
    CallError, CallId, Lights, LightsDeed, LightsEdit, LightsReason, LightsSubject, SessionError,
    Ticket, Topic,
    lights::{Keeping, TrialErrand},
    reply::Reply,
    ticket::{Settle, issue},
};

const DONE: &str = "ok";

impl Session {
    pub fn lights(&self) -> &Lights {
        &self.lights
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
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        match deed {
            LightsDeed::Preview => {
                self.change_lights(Lights::preview);
                self.show_what_is_previewed();

                return Ok(self.done_at_once(PreviewLights::METHOD));
            }

            LightsDeed::EndPreview => {
                self.leave_the_lights();

                return Ok(self.done_at_once(EndPreview::METHOD));
            }

            _ => self.leave_the_lights(),
        }

        match deed {
            LightsDeed::Turn { strip, is_on } => {
                let settings = self
                    .settings_of_a_strip(&strip)
                    .ok_or(SessionError::NotOffered(LightsReason::Gone.into()))?;

                self.ask_the_lights(
                    &SaveStrip {
                        strip,
                        settings: StripSettings {
                            is_used: is_on,
                            ..settings
                        },
                    },
                    false,
                )
            }

            LightsDeed::Show { strip, part, look } => {
                self.ask_the_lights(&SetLights { strip, part, look }, false)
            }

            LightsDeed::FollowThePrint { strip, part } => {
                self.ask_the_lights(&ReleaseLights { strip, part }, false)
            }

            LightsDeed::Apply { scene } => self.ask_the_lights(&ApplyScene { name: scene }, false),

            LightsDeed::DeleteScene { scene } => {
                self.ask_the_lights(&DeleteScene { name: scene }, false)
            }

            LightsDeed::Forget { strip } => self.ask_the_lights(&ForgetStrip { strip }, false),

            LightsDeed::Preview | LightsDeed::EndPreview | LightsDeed::Keep => {
                self.keep_the_lights()
            }
        }
    }

    fn keep_the_lights(&mut self) -> Result<Ticket<Acknowledged>, SessionError> {
        let keeping = self
            .change_lights(Lights::keep)
            .ok_or(SessionError::NotOffered(LightsReason::NothingOpen.into()))?;

        match keeping {
            Keeping::Strip(call) => self.ask_the_lights(&call, true),
            Keeping::Stages(call) => self.ask_the_lights(&call, true),
            Keeping::Scene(call) => self.ask_the_lights(&call, true),
        }
    }

    fn settings_of_a_strip(&self, strip: &str) -> Option<StripSettings> {
        self.lights.settings_of(strip).cloned()
    }

    fn ask_the_lights<C>(
        &mut self,
        call: &C,
        keeps: bool,
    ) -> Result<Ticket<Acknowledged>, SessionError>
    where
        C: Call<Reply = LightsStatus>,
    {
        let id = self.send(call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(id), C::METHOD);

        self.pending.insert(id, Pending::Lights { keeps, caller });

        Ok(ticket)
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
                lights.heard_of(status);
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
        id: i64,
        keeps: bool,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        if keeps {
            self.change_lights(|lights| lights.was_kept(answer.is_ok()));
        }

        match &answer {
            Ok(value) => {
                if let Ok(status) = serde_json::from_value::<LightsStatus>(value.clone()) {
                    self.change_lights(|lights| lights.heard_of(status));
                }
            }

            Err(_) => self.change_lights(Lights::look_again),
        }

        self.read_the_lights();
        self.settle(
            id,
            caller,
            answer.map(|_| DONE.into()).map_err(CallError::Refused),
        );
    }
}
