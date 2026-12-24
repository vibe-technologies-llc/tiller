use serde_json::{Map, Value};
use tiller_protocol::{
    Call, ErrorCode, RpcError,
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
    turns::{Subject, Waiting, check_again},
};
use crate::{
    CallError, CallId, FilmProbe, Notice, Phase, Question, Reason, SessionError, Ticket, Timelapse,
    TimelapseDeed, Topic,
    reply::Reply,
    ticket::{Settle, issue},
    timelapse::{SettingWaits, TimelapseReading, of_an_ended_render},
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
        self.change_timelapse(Timelapse::lost);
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

        if reading == TimelapseReading::Settings {
            self.refresh_timelapse_shown();
        }

        self.read_the_timelapse();
    }

    pub(super) fn work_on_the_timelapse(
        &mut self,
        deed: TimelapseDeed,
        agreed_to: Option<Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if let Some(files) = deed.files(self) {
            let tasks = files.tasks(self).map_err(SessionError::NotOffered)?;

            return Ok(self.work_on_files(tasks));
        }

        if matches!(deed, TimelapseDeed::Delete { .. }) {
            return Err(SessionError::NotOffered(Reason::NothingChosen));
        }

        if let TimelapseDeed::Set(ref change) = deed
            && change.changes_nothing(self.timelapse.settings())
        {
            let id = self.pending.next_id();
            let (ticket, caller) = issue(CallId(id), PostTimelapseSettings::METHOD);

            self.settle(id, caller, Ok(DONE.into()));

            return Ok(ticket);
        }

        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), method_of(&deed));

        let waiting = Waiting::Timelapse {
            deed,
            agreed_to,
            ticket: id,
            caller,
        };

        if let Some(Waiting::Timelapse {
            deed,
            ticket: id,
            caller,
            ..
        }) = self.turns.enter(Subject::Timelapse, waiting)
        {
            let sent = match deed {
                TimelapseDeed::Set(change) => {
                    let (setting, value) = change.into_parts();

                    let changed = Map::from_iter([(setting.to_owned(), value)]);

                    self.send_timelapse_settings(changed, vec![SettingWaits { id, caller }])
                }

                TimelapseDeed::SavePictures => self.do_at_the_timelapse(&SaveFrames {}, id, caller),
                TimelapseDeed::Render => self.do_at_the_timelapse(&RenderTimelapse {}, id, caller),

                TimelapseDeed::Delete { .. } => {
                    Err(SessionError::NotOffered(Reason::NothingChosen))
                }
            };

            if let Err(problem) = sent {
                self.turns.finish(&Subject::Timelapse);
                return Err(problem);
            }
        } else {
            self.refresh_timelapse_shown();
        }

        Ok(ticket)
    }

    pub(super) fn send_waiting_timelapse(
        &mut self,
        deed: TimelapseDeed,
        agreed_to: Option<&Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        match deed {
            TimelapseDeed::Set(first) => {
                self.send_waiting_timelapse_settings(first, agreed_to.cloned(), ticket, caller)
            }

            TimelapseDeed::Render | TimelapseDeed::SavePictures => {
                if let Err(refusal) =
                    check_again(deed.offer_with(self, self.timelapse.told()), agreed_to)
                {
                    self.settle(ticket, caller, Err(CallError::Refused(refusal)));
                    return false;
                }

                let sent = if matches!(deed, TimelapseDeed::Render) {
                    self.send(&RenderTimelapse {})
                } else {
                    self.send(&SaveFrames {})
                };

                match sent {
                    Ok(number) => {
                        self.pending
                            .insert(number, Pending::Timelapse { ticket, caller });
                        true
                    }

                    Err(unwritable) => {
                        self.settle(
                            ticket,
                            caller,
                            Err(CallError::Refused(RpcError {
                                code: ErrorCode::INTERNAL,
                                message: unwritable.to_string(),
                            })),
                        );
                        false
                    }
                }
            }

            TimelapseDeed::Delete { .. } => false,
        }
    }

    fn send_waiting_timelapse_settings(
        &mut self,
        first: crate::SettingChange,
        agreed_to: Option<Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        let mut batch = vec![(first, agreed_to, ticket, caller)];

        while let Some(Waiting::Timelapse {
            deed: TimelapseDeed::Set(next),
            agreed_to,
            ticket,
            caller,
        }) = self.turns.pop_front_if(&Subject::Timelapse, |waiting| {
            matches!(
                waiting,
                Waiting::Timelapse {
                    deed: TimelapseDeed::Set(_),
                    ..
                }
            )
        }) {
            batch.push((next, agreed_to, ticket, caller));
        }

        let mut tentative = self.timelapse.told().clone();
        let mut changed = Map::new();
        let mut callers = Vec::new();

        for (change, agreed_to, ticket, caller) in batch {
            let offer = TimelapseDeed::Set(change.clone()).offer_with(self, &tentative);

            if let Err(refusal) = check_again(offer, agreed_to.as_ref()) {
                self.settle(ticket, caller, Err(CallError::Refused(refusal)));
                continue;
            }

            tentative = change.over(&tentative);

            let (setting, value) = change.into_parts();

            changed.insert(setting.to_owned(), value);
            callers.push(SettingWaits { id: ticket, caller });
        }

        if changed.is_empty() {
            self.refresh_timelapse_shown();
            return false;
        }

        if tentative == *self.timelapse.told() {
            for waiting in callers {
                self.settle(waiting.id, waiting.caller, Ok(DONE.into()));
            }

            self.refresh_timelapse_shown();
            return false;
        }

        match self.send(&PostTimelapseSettings {
            changed: changed.clone(),
        }) {
            Ok(number) => {
                self.change_timelapse(|timelapse| timelapse.set_in_flight(changed));
                self.refresh_timelapse_shown();
                self.pending
                    .insert(number, Pending::TimelapseSettings(callers));
                true
            }

            Err(unwritable) => {
                let refusal = RpcError {
                    code: ErrorCode::INTERNAL,
                    message: unwritable.to_string(),
                };

                for waiting in callers {
                    self.settle(
                        waiting.id,
                        waiting.caller,
                        Err(CallError::Refused(refusal.clone())),
                    );
                }

                self.refresh_timelapse_shown();
                false
            }
        }
    }

    fn do_at_the_timelapse<C: Call>(
        &mut self,
        call: &C,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> Result<(), SessionError> {
        let number = self.send(call).map_err(SessionError::Unwritable)?;

        self.pending
            .insert(number, Pending::Timelapse { ticket, caller });

        Ok(())
    }

    fn send_timelapse_settings(
        &mut self,
        changed: Map<String, Value>,
        callers: Vec<SettingWaits>,
    ) -> Result<(), SessionError> {
        let number = self
            .send(&PostTimelapseSettings {
                changed: changed.clone(),
            })
            .map_err(SessionError::Unwritable)?;

        self.change_timelapse(|timelapse| timelapse.set_in_flight(changed));
        self.refresh_timelapse_shown();
        self.pending
            .insert(number, Pending::TimelapseSettings(callers));

        Ok(())
    }

    fn refresh_timelapse_shown(&mut self) {
        let waiting: Vec<_> = self
            .turns
            .waiting(&Subject::Timelapse)
            .filter_map(|waiting| match waiting {
                Waiting::Timelapse {
                    deed: TimelapseDeed::Set(change),
                    ..
                } => {
                    let (setting, value) = change.parts();

                    Some((setting, value.clone()))
                }

                _ => None,
            })
            .collect();

        self.change_timelapse(|timelapse| {
            timelapse.show_with(waiting.iter().map(|(setting, value)| (*setting, value)));
        });
    }

    pub(super) fn the_timelapse_settings_were_answered(
        &mut self,
        callers: Vec<SettingWaits>,
        answer: Result<Value, RpcError>,
    ) {
        let refusal = answer.as_ref().err().cloned();
        let told = match reply_to::<PostTimelapseSettings>(answer) {
            Reply::Told(settings) => Some(settings),
            Reply::NotServed | Reply::Failed(_) => None,
        };

        self.change_timelapse(|timelapse| timelapse.change_was_answered(told));

        for waiting in callers {
            let answer = refusal.clone().map_or_else(
                || Ok(DONE.into()),
                |refusal| Err(CallError::Refused(refusal)),
            );

            self.settle(waiting.id, waiting.caller, answer);
        }

        self.finish_a_turn(&Subject::Timelapse);
        self.refresh_timelapse_shown();
        self.read_the_timelapse();
    }

    pub(super) fn a_timelapse_deed_was_answered(
        &mut self,
        ticket: i64,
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
            ticket,
            caller,
            answer.map(|_| DONE.into()).map_err(CallError::Refused),
        );
        self.change_timelapse(Timelapse::heard_of_a_print);
        self.finish_a_turn(&Subject::Timelapse);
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
        let renders = self.pending.take_renders();
        let had_one = !renders.is_empty();

        for (ticket, caller) in renders {
            self.settle(ticket, caller, Ok(DONE.into()));
        }

        if had_one {
            self.finish_a_turn(&Subject::Timelapse);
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

fn method_of(deed: &TimelapseDeed) -> &'static str {
    match deed {
        TimelapseDeed::Set(_) => PostTimelapseSettings::METHOD,
        TimelapseDeed::SavePictures => SaveFrames::METHOD,
        TimelapseDeed::Render => RenderTimelapse::METHOD,
        TimelapseDeed::Delete { .. } => "",
    }
}
