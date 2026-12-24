use std::time::Duration;

use tiller_protocol::calls::{
    cameras::{Camera, CameraList, CameraOptions, CameraSettings, FoundCamera, stream_path},
    server::ServerConfig,
    webcams::{Webcam, WebcamList},
};

use super::{CameraChange, CameraWaits, Finish, NextErrand, draft::Drafts, place::needs_the_paths};
use crate::reply::Reply;

const CONTROLS_SETTLE_WITHIN: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CameraReading {
    Ours,
    Webcams,
    Paths,
    Options { uid: String, tries_again: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Look {
    #[default]
    Due,
    UnderWay {
        is_outdated: bool,
    },
    Done,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unread,
    Read,
    Old,
    Absent,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Options {
    #[default]
    Unread,
    Read(Box<CameraOptions>),
    Failed(String),
}

#[derive(Default)]
pub struct Cameras {
    is_used: bool,
    is_ours: bool,
    stage: Stage,
    list: CameraList,
    webcams: Option<Vec<Webcam>>,
    paths: Option<Vec<String>>,
    list_look: Look,
    webcams_look: Look,
    paths_look: Look,
    drafts: Drafts,
    options: Options,
    options_look: Look,
    tries_encoders_again: bool,
    controls_settled: Option<Duration>,
    revision: u64,
}

impl Look {
    fn begin(&mut self) -> bool {
        let is_due = *self == Self::Due;

        if is_due {
            *self = Self::UnderWay { is_outdated: false };
        }

        is_due
    }

    fn end(&mut self) {
        *self = match self {
            Self::UnderWay { is_outdated: true } | Self::Due => Self::Due,
            Self::UnderWay { is_outdated: false } | Self::Done => Self::Done,
        };
    }

    fn again(&mut self) {
        *self = match self {
            Self::UnderWay { .. } => Self::UnderWay { is_outdated: true },
            Self::Due | Self::Done => Self::Due,
        };
    }
}

impl Cameras {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_known(&self) -> bool {
        matches!(self.stage, Stage::Read | Stage::Old | Stage::Absent) && self.webcams.is_some()
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn has_one_that_is_on(&self) -> bool {
        self.list
            .cameras
            .iter()
            .any(|camera| camera.settings.enabled)
            || self.of_others().next().is_some()
    }

    pub(super) fn serves_its_own(&self) -> bool {
        self.is_ours && self.stage != Stage::Absent
    }

    pub(super) fn ours(&self) -> &[Camera] {
        &self.list.cameras
    }

    pub(super) fn is_old(&self) -> bool {
        self.stage == Stage::Old
    }

    pub(super) fn ours_called(&self, uid: &str) -> Option<&Camera> {
        self.list.cameras.iter().find(|camera| camera.uid == uid)
    }

    pub(super) fn webcams(&self) -> &[Webcam] {
        self.webcams.as_deref().unwrap_or_default()
    }

    pub(super) fn of_others(&self) -> impl Iterator<Item = &Webcam> {
        self.webcams()
            .iter()
            .filter(|webcam| webcam.enabled && !self.is_one_of_ours(webcam))
    }

    pub(super) fn found(&self) -> &[FoundCamera] {
        &self.list.found
    }

    pub(super) fn missing_program(&self) -> Option<&str> {
        self.list
            .trouble
            .as_deref()
            .filter(|_| self.list.ffmpeg.is_none())
    }

    pub(super) fn paths(&self) -> &[String] {
        self.paths.as_deref().unwrap_or_default()
    }

    pub(super) fn waits_for_the_paths(&self) -> bool {
        self.is_ours && self.paths.is_none()
    }

    pub(super) fn options(&self) -> &Options {
        &self.options
    }

    pub(super) fn set_up(&self) -> Option<&str> {
        self.drafts.uid()
    }

    pub(super) fn changes_were_lost(&self) -> bool {
        self.drafts.was_lost()
    }

    pub(super) fn is_being_kept(&self) -> bool {
        self.drafts.is_being_kept()
    }

    pub(super) fn settings_as_changed(&self, camera: &Camera) -> CameraSettings {
        self.drafts.over(&camera.uid, &camera.settings)
    }

    pub(super) fn has_changes(&self, camera: &Camera) -> bool {
        self.settings_as_changed(camera) != camera.settings
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn is_served_by(&mut self, is_ours: bool) {
        if self.is_ours != is_ours {
            self.is_ours = is_ours;
            self.changed();
        }

        if !is_ours && matches!(self.stage, Stage::Unread | Stage::Old) {
            self.stage = Stage::Read;
            self.list = CameraList::default();
            self.changed();
        }
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
        self.look_again();
    }

    pub(crate) fn look_again(&mut self) {
        self.list_look.again();
        self.webcams_look.again();
        self.paths_look.again();
    }

    pub(crate) fn try_again(&mut self) {
        if let Stage::Failed(_) = self.stage {
            self.stage = Stage::Unread;
            self.changed();
        }

        self.look_again();
    }

    pub(crate) fn lost(&mut self) -> Vec<CameraWaits> {
        self.list_look = Look::Due;
        self.webcams_look = Look::Due;
        self.paths_look = Look::Due;
        self.options_look = Look::Due;
        self.controls_settled = None;

        self.stage = match self.stage {
            Stage::Read | Stage::Old => Stage::Old,
            Stage::Unread | Stage::Absent | Stage::Failed(_) => Stage::Unread,
        };

        self.changed();
        self.drafts.lost()
    }

    pub(crate) fn next_look(&self) -> Option<Duration> {
        self.controls_settled
    }

    pub(crate) fn look_at_what_has_settled(&mut self, now: Duration) -> bool {
        let is_due = self.controls_settled.take_if(|due| *due <= now).is_some();

        if is_due {
            self.options_look.again();
        }

        is_due
    }

    pub(crate) fn next_reading(&mut self) -> Option<CameraReading> {
        if !self.is_used {
            return None;
        }

        if self.is_ours && self.stage != Stage::Absent && self.list_look.begin() {
            return Some(CameraReading::Ours);
        }

        if self.webcams_look.begin() {
            return Some(CameraReading::Webcams);
        }

        if self.is_ours && self.has_an_address_without_a_host() && self.paths_look.begin() {
            return Some(CameraReading::Paths);
        }

        let uid = self
            .drafts
            .uid()
            .filter(|uid| self.ours_called(uid).is_some())?
            .to_owned();

        self.options_look.begin().then(|| CameraReading::Options {
            uid,
            tries_again: std::mem::take(&mut self.tries_encoders_again),
        })
    }

    pub(crate) fn took_ours(&mut self, reply: Reply<CameraList>) -> Vec<CameraWaits> {
        self.list_look.end();

        match reply {
            Reply::Told(list) => {
                if self.list != list || self.stage != Stage::Read {
                    self.stage = Stage::Read;
                    self.list = list;
                    self.changed();
                }
            }

            Reply::NotServed => {
                self.stage = Stage::Absent;
                self.changed();
            }

            Reply::Failed(_) if matches!(self.stage, Stage::Read | Stage::Old) => {}

            Reply::Failed(words) => {
                self.stage = Stage::Failed(words);
                self.changed();
            }
        }

        self.close_what_is_gone()
    }

    pub(crate) fn hold_ours(&mut self, cameras: Vec<Camera>) -> Vec<CameraWaits> {
        if self.list.cameras != cameras || self.is_old() {
            self.stage = Stage::Read;
            self.list.cameras = cameras;
            self.changed();
        }

        self.close_what_is_gone()
    }

    pub(crate) fn took_the_webcams(&mut self, reply: Reply<WebcamList>) {
        self.webcams_look.end();

        match reply {
            Reply::Told(list) => self.hold_the_webcams(list.webcams),
            Reply::NotServed => self.hold_the_webcams(Vec::new()),

            Reply::Failed(_) if self.webcams.is_some() => {}
            Reply::Failed(_) if self.is_ours => self.hold_the_webcams(Vec::new()),

            Reply::Failed(words) => {
                self.stage = Stage::Failed(words);
                self.changed();
            }
        }
    }

    pub(crate) fn hold_the_webcams(&mut self, webcams: Vec<Webcam>) {
        if self.webcams.as_ref() != Some(&webcams) {
            self.webcams = Some(webcams);
            self.changed();
        }
    }

    pub(crate) fn took_the_paths(&mut self, reply: Reply<ServerConfig>) {
        self.paths_look.end();

        let paths = match reply {
            Reply::Told(config) => config
                .config
                .get("cameras")
                .and_then(|cameras| cameras.get("paths"))
                .and_then(|paths| paths.as_object())
                .map_or_default(|paths| paths.keys().cloned().collect()),

            _ => self.paths().to_vec(),
        };

        if self.paths.as_ref() != Some(&paths) {
            self.paths = Some(paths);
            self.changed();
        }
    }

    pub(crate) fn took_the_options(&mut self, uid: &str, reply: Reply<CameraOptions>) {
        self.options_look.end();

        if self.drafts.uid() != Some(uid) {
            return;
        }

        let options = match reply {
            Reply::Told(options) => Options::Read(Box::new(options)),

            Reply::NotServed | Reply::Failed(_) if matches!(self.options, Options::Read(_)) => {
                return;
            }

            Reply::NotServed => Options::Failed(String::new()),
            Reply::Failed(words) => Options::Failed(words),
        };

        if self.options != options {
            self.options = options;
            self.changed();
        }
    }

    pub(crate) fn begin_to_set_up(&mut self, uid: &str) -> Vec<CameraWaits> {
        if self.drafts.uid() != Some(uid) {
            self.options = Options::Unread;
        }

        self.options_look.again();
        self.changed();
        self.drafts.open(uid)
    }

    pub(crate) fn leave_the_settings(&mut self) -> Vec<CameraWaits> {
        self.options = Options::Unread;
        self.controls_settled = None;
        self.changed();
        self.drafts.leave()
    }

    pub(crate) fn try_the_encoders_again(&mut self) {
        self.tries_encoders_again = true;
        self.options = Options::Unread;
        self.options_look.again();
        self.changed();
    }

    pub(crate) fn change(
        &mut self,
        change: CameraChange,
        waiting: CameraWaits,
    ) -> Option<CameraWaits> {
        self.changed();
        self.drafts.add(change, waiting)
    }

    pub(crate) fn finish(&mut self, finish: Finish, waiting: CameraWaits) -> Option<CameraWaits> {
        self.changed();
        self.drafts.finish(finish, waiting)
    }

    pub(crate) fn switch(&mut self, uid: String, is_on: bool, waiting: CameraWaits) {
        self.changed();
        self.drafts.switch(uid, is_on, waiting);
    }

    pub(crate) fn remove(&mut self, uid: String, waiting: CameraWaits) {
        self.changed();
        self.drafts.remove(uid, waiting);
    }

    pub(crate) fn next_errand(&mut self) -> NextErrand {
        let Self { drafts, list, .. } = self;

        drafts.next_errand(|uid| {
            list.cameras
                .iter()
                .find(|camera| camera.uid == uid)
                .map(|camera| &camera.settings)
        })
    }

    pub(crate) fn errand_was_answered(
        &mut self,
        was_done: bool,
        camera: Option<Camera>,
        now: Duration,
    ) -> (Vec<CameraWaits>, Vec<CameraWaits>) {
        let answered = self.drafts.answered(was_done);

        let forgotten = match (answered.removed.as_deref(), camera) {
            (Some(uid), _) => self.drop_one(uid),

            (None, Some(camera)) => {
                self.hold_one(camera);
                Vec::new()
            }

            (None, None) => Vec::new(),
        };

        if answered.touched_the_device {
            self.controls_settled = Some(now + CONTROLS_SETTLE_WITHIN);
        }

        if answered.refreshes_list {
            self.look_again();
        }

        self.changed();
        (answered.callers, forgotten)
    }

    pub(crate) fn hold_one(&mut self, camera: Camera) {
        let known = self
            .list
            .cameras
            .iter_mut()
            .find(|known| known.uid == camera.uid);

        match known {
            Some(known) => *known = camera,
            None => self.list.cameras.push(camera),
        }

        self.changed();
    }

    pub(crate) fn drop_one(&mut self, uid: &str) -> Vec<CameraWaits> {
        self.list.cameras.retain(|camera| camera.uid != uid);
        self.changed();
        self.close_what_is_gone()
    }

    fn close_what_is_gone(&mut self) -> Vec<CameraWaits> {
        let is_gone = self.stage == Stage::Read
            && self
                .drafts
                .uid()
                .is_some_and(|uid| self.ours_called(uid).is_none());

        if is_gone {
            self.leave_the_settings()
        } else {
            Vec::new()
        }
    }

    fn is_one_of_ours(&self, webcam: &Webcam) -> bool {
        self.ours_called(&webcam.uid).is_some()
            || webcam.stream_url.contains(&stream_path(&webcam.uid))
    }

    fn has_an_address_without_a_host(&self) -> bool {
        self.of_others().any(|webcam| {
            needs_the_paths(&webcam.stream_url) || needs_the_paths(&webcam.snapshot_url)
        })
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}
