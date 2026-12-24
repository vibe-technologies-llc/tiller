use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        cameras::{
            AddCamera, Camera, CameraItem, DeleteCamera, EndCameraTrial, GetCameraOptions,
            ListCameras, SaveCamera, TryCamera,
        },
        printer::Acknowledged,
        server::GetServerConfig,
        webcams::{ListWebcams, Webcam},
    },
};

use super::{
    Phase, Session, TILLER,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, CameraDeed, CameraReason, Cameras, SessionError, Ticket, Topic,
    cameras::{CameraErrand, CameraReading, CameraWaits, Finish, NextErrand},
    ticket::{Settle, issue},
};

const DONE: &str = "ok";

impl Session {
    pub fn cameras(&self) -> &Cameras {
        &self.cameras
    }

    pub fn read_cameras(&mut self) {
        self.change_cameras(Cameras::want);
        self.read_the_cameras();
    }

    pub fn read_cameras_again(&mut self) {
        self.change_cameras(Cameras::try_again);
        self.read_the_cameras();
    }

    pub fn look_at_the_cameras_again(&mut self) {
        self.change_cameras(Cameras::look_again);
        self.read_the_cameras();
    }

    pub fn set_up_a_camera(&mut self, uid: &str) {
        let forgotten = self.change_cameras(|cameras| {
            cameras.want();
            cameras.begin_to_set_up(uid)
        });

        self.settle_as_lost(forgotten);
        self.go_on_with_the_cameras();
    }

    pub fn leave_the_camera_settings(&mut self) {
        let forgotten = self.change_cameras(Cameras::leave_the_settings);

        self.settle_as_lost(forgotten);
        self.go_on_with_the_cameras();
    }

    pub fn try_the_encoders_again(&mut self) {
        self.change_cameras(Cameras::try_the_encoders_again);
        self.read_the_cameras();
    }

    pub(super) fn change_cameras<T>(&mut self, change: impl FnOnce(&mut Cameras) -> T) -> T {
        let before = self.cameras.revision();
        let result = change(&mut self.cameras);

        if self.cameras.revision() != before {
            self.changes.note(Topic::Cameras);
        }

        result
    }

    pub(super) fn lose_the_cameras(&mut self) {
        let lost = self.change_cameras(Cameras::lost);

        self.settle_as_lost(lost);
    }

    pub(super) fn read_the_cameras(&mut self) {
        if !self.cameras.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.server.is_some() {
            let is_ours = self.has_component(TILLER);

            self.change_cameras(|cameras| cameras.is_served_by(is_ours));
        }

        while let Some(reading) = self.cameras.next_reading() {
            let step = Step::Cameras(reading.clone());

            match reading {
                CameraReading::Ours => self.ask(&ListCameras {}, step),
                CameraReading::Webcams => self.ask(&ListWebcams {}, step),
                CameraReading::Paths => self.ask(&GetServerConfig {}, step),

                CameraReading::Options { uid, tries_again } => self.ask(
                    &GetCameraOptions {
                        uid: Some(uid),
                        source: None,
                        try_encoders_again: tries_again,
                    },
                    step,
                ),
            }
        }
    }

    pub(super) fn took_the_cameras(
        &mut self,
        reading: &CameraReading,
        answer: Result<Value, RpcError>,
    ) {
        let forgotten = self.change_cameras(|cameras| match reading {
            CameraReading::Ours => cameras.took_ours(reply_to::<ListCameras>(answer)),

            CameraReading::Webcams => {
                cameras.took_the_webcams(reply_to::<ListWebcams>(answer));
                Vec::new()
            }

            CameraReading::Paths => {
                cameras.took_the_paths(reply_to::<GetServerConfig>(answer));
                Vec::new()
            }

            CameraReading::Options { uid, .. } => {
                cameras.took_the_options(uid, reply_to::<GetCameraOptions>(answer));
                Vec::new()
            }
        });

        self.settle_as_lost(forgotten);
        self.go_on_with_the_cameras();
    }

    pub(super) fn heard_of_our_cameras(&mut self, now: Vec<Camera>) {
        if !self.cameras.is_used() {
            return;
        }

        let forgotten = self.change_cameras(|cameras| cameras.hold_ours(now));

        self.settle_as_lost(forgotten);
        self.go_on_with_the_cameras();
    }

    pub(super) fn heard_of_the_webcams(&mut self, webcams: &[Webcam]) {
        if self.cameras.is_used() {
            self.change_cameras(|cameras| cameras.hold_the_webcams(webcams.to_vec()));
            self.read_the_cameras();
        }
    }

    pub(super) fn look_at_what_has_settled_in_a_camera(&mut self) {
        let now = self.now;

        if self.cameras.look_at_what_has_settled(now) {
            self.read_the_cameras();
        }
    }

    pub(super) fn work_on_the_cameras(
        &mut self,
        deed: CameraDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if let Some(finish) = deed.finish() {
            let method = match finish {
                Finish::Keep => SaveCamera::METHOD,
                Finish::TakeBack => EndCameraTrial::METHOD,
            };

            return Ok(self.wait_for_a_camera_errand(method, |cameras, waiting| {
                cameras.finish(finish, waiting)
            }));
        }

        match deed {
            CameraDeed::Change(change) => Ok(self
                .wait_for_a_camera_errand(TryCamera::METHOD, |cameras, waiting| {
                    cameras.change(change, waiting)
                })),

            CameraDeed::PutOn { source, name } => {
                self.do_with_a_camera(&AddCamera { source, name })
            }

            CameraDeed::Switch { uid, is_on } => Ok(self.wait_for_a_camera_errand(
                SaveCamera::METHOD,
                |cameras, waiting| {
                    cameras.switch(uid, is_on, waiting);
                    None
                },
            )),

            CameraDeed::Remove { uid, .. } => Ok(self.wait_for_a_camera_errand(
                DeleteCamera::METHOD,
                |cameras, waiting| {
                    cameras.remove(uid, waiting);
                    None
                },
            )),

            CameraDeed::Keep | CameraDeed::TakeBack => {
                Err(SessionError::NotOffered(CameraReason::NotOpen.into()))
            }
        }
    }

    fn do_with_a_camera<C: Call>(
        &mut self,
        call: &C,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let number = self.send(call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), C::METHOD);

        self.pending.insert(number, Pending::Camera { caller });

        Ok(ticket)
    }

    pub(super) fn a_camera_deed_was_answered(
        &mut self,
        id: i64,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        let settled = answer.map(|value| {
            if let Ok(item) = serde_json::from_value::<CameraItem>(value) {
                self.change_cameras(|cameras| cameras.hold_one(item.camera));
            }

            DONE.into()
        });

        self.settle(id, caller, settled.map_err(CallError::Refused));
        self.look_at_the_cameras_again();
    }

    fn wait_for_a_camera_errand(
        &mut self,
        method: &'static str,
        ask: impl FnOnce(&mut Cameras, CameraWaits) -> Option<CameraWaits>,
    ) -> Ticket<Acknowledged> {
        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), method);

        let turned_away = self.change_cameras(|cameras| ask(cameras, CameraWaits { id, caller }));

        self.settle_as_lost(turned_away.into_iter().collect());
        self.go_on_with_the_cameras();
        ticket
    }

    fn go_on_with_the_cameras(&mut self) {
        if matches!(self.phase, Phase::Waiting | Phase::Live) {
            loop {
                match self.cameras.next_errand() {
                    NextErrand::None => break,

                    NextErrand::Refused(callers) => {
                        self.settle_as_gone(callers);
                    }

                    NextErrand::Send(errand) => {
                        let sent = match errand {
                            CameraErrand::Try { uid, settings } => self.send(&TryCamera {
                                uid: Some(uid),
                                settings: *settings,
                            }),

                            CameraErrand::Keep { uid, settings }
                            | CameraErrand::Switch { uid, settings } => self.send(&SaveCamera {
                                uid: Some(uid),
                                settings: *settings,
                            }),

                            CameraErrand::Remove { uid } => self.send(&DeleteCamera { uid }),
                            CameraErrand::EndTheTrial => self.send(&EndCameraTrial {}),
                        };

                        match sent {
                            Ok(number) => {
                                self.pending.insert(number, Pending::CameraErrand);
                                break;
                            }

                            Err(unwritable) => self.a_camera_errand_was_answered(Err(RpcError {
                                code: ErrorCode::INTERNAL,
                                message: unwritable.to_string(),
                            })),
                        }
                    }
                }
            }
        }

        self.read_the_cameras();
    }

    pub(super) fn a_camera_errand_was_answered(&mut self, answer: Result<Value, RpcError>) {
        let now = self.now;
        let refusal = answer.as_ref().err().cloned();
        let camera = answer
            .ok()
            .and_then(|value| serde_json::from_value::<CameraItem>(value).ok())
            .map(|item| item.camera);

        let (answered, forgotten) = self
            .change_cameras(|cameras| cameras.errand_was_answered(refusal.is_none(), camera, now));

        for waiting in answered {
            let answer = refusal.clone().map_or_else(
                || Ok(DONE.into()),
                |refusal| Err(CallError::Refused(refusal)),
            );

            self.settle(waiting.id, waiting.caller, answer);
        }

        self.settle_as_lost(forgotten);
        self.go_on_with_the_cameras();
    }

    fn settle_as_lost(&mut self, waiting: Vec<CameraWaits>) {
        for CameraWaits { id, caller } in waiting {
            self.settle(id, caller, Err(CallError::Lost));
        }
    }

    fn settle_as_gone(&mut self, waiting: Vec<CameraWaits>) {
        for CameraWaits { id, caller } in waiting {
            self.settle(
                id,
                caller,
                Err(CallError::Refused(RpcError {
                    code: ErrorCode::INVALID_PARAMS,
                    message: CameraReason::NotThere.to_string(),
                })),
            );
        }
    }
}
