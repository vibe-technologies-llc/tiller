use serde_json::Value;
use tiller_protocol::{
    Call, RpcError,
    calls::{
        printer::Acknowledged,
        timelapse::{
            GetLastFrame, GetTimelapseSettings, GetTimelapseStatus, PostTimelapseSettings,
            RenderEvent, RenderTimelapse, SaveFrames, TimelapseEvent,
        },
        webcams::{ListWebcams, Webcam},
    },
};

use super::{
    Session, TILLER,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, FilmProbe, Notice, Phase, Reason, SessionError, Ticket, Timelapse,
    TimelapseDeed, Topic,
    reply::Reply,
    ticket::{Settle, issue},
    timelapse::{SettingChange, SettingWaits, TimelapseReading, of_an_ended_render},
};

const TIMELAPSE: &str = "timelapse";
const DONE: &str = "ok";

impl Session {
    pub fn timelapse(&self) -> &Timelapse {
        &self.timelapse
    }

    pub fn read_timelapse(&mut self) {
        let now = self.now;

        self.change_timelapse(|timelapse| timelapse.want(now));
        self.read_the_timelapse();
    }

    pub fn read_timelapse_again(&mut self) {
        self.change_timelapse(Timelapse::try_again);
        self.read_the_timelapse();
    }

    pub fn look_at_the_timelapse_again(&mut self) {
        let now = self.now;

        self.change_timelapse(|timelapse| timelapse.look_again(now));
        self.read_the_timelapse();
    }

    pub fn film_was_measured(&mut self, probe: FilmProbe) {
        let (film, modified, length) = probe.end();

        self.change_timelapse(|timelapse| timelapse.measured(film, modified, length));
    }

    pub(super) fn change_timelapse<T>(&mut self, change: impl FnOnce(&mut Timelapse) -> T) -> T {
        let before = self.timelapse.revision();
        let result = change(&mut self.timelapse);

        if self.timelapse.revision() != before {
            self.changes.note(Topic::Timelapse);
        }

        result
    }

    pub(super) fn lose_the_timelapse(&mut self) {
        for waiting in self.change_timelapse(Timelapse::lost) {
            self.settle(waiting.id, waiting.caller, Err(CallError::Lost));
        }
    }

    pub(super) fn read_the_timelapse(&mut self) {
        if !self.timelapse.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.server.is_some() {
            if !self.has_component(TIMELAPSE) {
                self.change_timelapse(Timelapse::is_not_served);
                return;
            }

            let is_ours = self.has_component(TILLER);

            self.change_timelapse(|timelapse| timelapse.is_served_by(is_ours));
        }

        while let Some(reading) = self.timelapse.next_reading() {
            let step = Step::Timelapse(reading);

            match reading {
                TimelapseReading::Settings => self.ask(&GetTimelapseSettings {}, step),
                TimelapseReading::Status => self.ask(&GetTimelapseStatus {}, step),
                TimelapseReading::LastFrame => self.ask(&GetLastFrame {}, step),
                TimelapseReading::Cameras => self.ask(&ListWebcams {}, step),
            }
        }
    }

    pub(super) fn took_the_timelapse(
        &mut self,
        reading: TimelapseReading,
        answer: Result<Value, RpcError>,
    ) {
        let now = self.now;

        self.change_timelapse(|timelapse| match reading {
            TimelapseReading::Settings => {
                timelapse.took_the_settings(reply_to::<GetTimelapseSettings>(answer));
            }

            TimelapseReading::Status => {
                timelapse.took_the_status(reply_to::<GetTimelapseStatus>(answer), now);
            }

            TimelapseReading::LastFrame => {
                timelapse.took_the_last_picture(reply_to::<GetLastFrame>(answer), now);
            }

            TimelapseReading::Cameras => {
                timelapse.took_the_cameras(reply_to::<ListWebcams>(answer));
            }
        });
        self.read_the_timelapse();
    }

    pub(super) fn work_on_the_timelapse(
        &mut self,
        deed: TimelapseDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if let Some(files) = deed.files(self) {
            let tasks = files.tasks(self).map_err(SessionError::NotOffered)?;

            return Ok(self.work_on_files(tasks));
        }

        match deed {
            TimelapseDeed::Set(change) => Ok(self.change_a_timelapse_setting(change)),
            TimelapseDeed::SavePictures => self.do_at_the_timelapse(&SaveFrames {}),
            TimelapseDeed::Render => self.do_at_the_timelapse(&RenderTimelapse {}),
            TimelapseDeed::Delete { .. } => Err(SessionError::NotOffered(Reason::NothingChosen)),
        }
    }

    fn do_at_the_timelapse<C: Call>(
        &mut self,
        call: &C,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let number = self.send(call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), C::METHOD);

        self.pending.insert(number, Pending::Timelapse { caller });

        Ok(ticket)
    }

    fn change_a_timelapse_setting(&mut self, change: SettingChange) -> Ticket<Acknowledged> {
        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), PostTimelapseSettings::METHOD);

        if change.changes_nothing(self.timelapse.settings()) {
            self.settle(id, caller, Ok(DONE.into()));
        } else {
            let (setting, value) = change.into_parts();

            self.change_timelapse(|timelapse| {
                timelapse.change(setting, value, SettingWaits { id, caller });
            });
            self.send_the_timelapse_settings();
        }

        ticket
    }

    fn send_the_timelapse_settings(&mut self) {
        let Some(changed) = self.timelapse.next_change() else {
            return;
        };

        match self.send(&PostTimelapseSettings { changed }) {
            Ok(number) => self.pending.insert(number, Pending::TimelapseSettings),

            Err(unwritable) => {
                self.the_timelapse_settings_were_answered(Err(RpcError {
                    code: tiller_protocol::ErrorCode::INTERNAL,
                    message: unwritable.to_string(),
                }));
            }
        }
    }

    pub(super) fn the_timelapse_settings_were_answered(&mut self, answer: Result<Value, RpcError>) {
        let refusal = answer.as_ref().err().cloned();
        let told = match reply_to::<PostTimelapseSettings>(answer) {
            Reply::Told(settings) => Some(settings),
            Reply::NotServed | Reply::Failed(_) => None,
        };

        for waiting in self.change_timelapse(|timelapse| timelapse.change_was_answered(told)) {
            let answer = refusal.clone().map_or_else(
                || Ok(DONE.into()),
                |refusal| Err(CallError::Refused(refusal)),
            );

            self.settle(waiting.id, waiting.caller, answer);
        }

        self.send_the_timelapse_settings();
        self.read_the_timelapse();
    }

    pub(super) fn a_timelapse_deed_was_answered(
        &mut self,
        id: i64,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        if let Ok(value) = &answer
            && let Ok(TimelapseEvent::Render(RenderEvent::Skipped { msg })) =
                serde_json::from_value(value.clone())
        {
            self.changes.told.push(Notice::of_a_skipped_render(&msg));
        }

        self.settle(
            id,
            caller,
            answer.map(|_| DONE.into()).map_err(CallError::Refused),
        );
        self.change_timelapse(Timelapse::heard_of_a_print);
        self.read_the_timelapse();
    }

    pub(super) fn heard_of_the_timelapse(&mut self, event: TimelapseEvent) {
        let now = self.now;

        match event {
            TimelapseEvent::NewFrame(picture) => {
                self.change_timelapse(|timelapse| timelapse.heard_of_a_picture(picture, now));
            }

            TimelapseEvent::Render(event) => {
                self.changes.told.extend(of_an_ended_render(&event));
                self.change_timelapse(|timelapse| timelapse.heard_of_a_render(&event));

                if matches!(
                    event,
                    RenderEvent::Started { .. } | RenderEvent::Running { .. }
                ) {
                    self.the_video_is_on_its_way();
                }
            }
        }

        self.read_the_timelapse();
    }

    fn the_video_is_on_its_way(&mut self) {
        for (id, caller) in self.pending.take_renders() {
            self.settle(id, caller, Ok(DONE.into()));
        }
    }

    pub(super) fn heard_of_the_cameras(&mut self, webcams: &[Webcam]) {
        self.change_timelapse(|timelapse| timelapse.hold_the_cameras(webcams));
    }

    pub(super) fn a_print_was_heard_of(&mut self) {
        self.timelapse.heard_of_a_print();
        self.read_the_timelapse();
    }

    pub(super) fn follow_the_job_for_the_timelapse(&mut self) {
        let is_printing = self.printer.has_a_job();

        if self.change_timelapse(|timelapse| timelapse.follow_the_job(is_printing)) {
            self.read_the_timelapse();
        }
    }
}
