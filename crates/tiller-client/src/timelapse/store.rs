use std::{collections::HashMap, time::Duration};

use serde_json::{Map, Value};
use tiller_protocol::calls::{
    timelapse::{LastFrame, NewFrame, RenderEvent, TimelapseSettings, TimelapseStatus},
    webcams::{Webcam, WebcamList},
};

use super::changes::{SettingChanges, Waiting};
use crate::{FilePath, reply::Reply};

const FRAMES: &str = "timelapse_frames";
const OUR_CAMERAS: &str = "/tiller/camera/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Settings,
    Status,
    LastFrame,
    Cameras,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unread,
    Read,
    Absent,
    Failed(String),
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

#[derive(Clone, Debug, PartialEq, Eq)]
struct LastPicture {
    file: String,
    heard: Duration,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Recorded {
    pub print: Option<String>,
    pub is_recording: Option<bool>,
    pub pictures: u32,
    pub missed: Option<u32>,
    pub waits_for_its_video: bool,
    pub is_known: bool,
    pub trouble: Option<String>,
    last: Option<LastPicture>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Render {
    pub percent: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Camera {
    pub name: String,
    pub uid: String,
    pub look: Option<String>,
}

#[derive(Default)]
pub struct Timelapse {
    is_used: bool,
    is_ours: bool,
    stage: Stage,
    told: TimelapseSettings,
    shown: TimelapseSettings,
    changes: SettingChanges,
    recorded: Recorded,
    render: Option<Render>,
    cameras: Option<Vec<Camera>>,
    looked: Duration,
    was_printing: bool,
    settings_look: Look,
    recorded_look: Look,
    cameras_look: Look,
    lengths: HashMap<FilePath, (Option<Duration>, Option<Duration>)>,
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

impl Camera {
    fn of(webcam: &Webcam) -> Self {
        let look = webcam
            .snapshot_url
            .find(OUR_CAMERAS)
            .and_then(|start| webcam.snapshot_url.get(start..))
            .map(str::to_owned);

        Self {
            name: webcam.name.clone(),
            uid: webcam.uid.clone(),
            look,
        }
    }
}

impl Timelapse {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn is_known(&self) -> bool {
        self.stage == Stage::Read
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn is_on(&self) -> bool {
        self.shown.enabled
    }

    pub(super) fn is_ours(&self) -> bool {
        self.is_ours
    }

    pub(crate) fn settings(&self) -> &TimelapseSettings {
        &self.shown
    }

    pub(super) fn recorded(&self) -> &Recorded {
        &self.recorded
    }

    pub(super) fn render(&self) -> Option<Render> {
        self.render
    }

    pub(super) fn cameras(&self) -> Option<&[Camera]> {
        self.cameras.as_deref()
    }

    pub(super) fn camera(&self) -> Option<&Camera> {
        let cameras = self.cameras.as_deref()?;
        let wanted = self.shown.camera.as_str();

        if wanted.is_empty() {
            return cameras.first();
        }

        cameras
            .iter()
            .find(|camera| camera.uid == wanted)
            .or_else(|| cameras.iter().find(|camera| camera.name == wanted))
    }

    pub(super) fn picture(&self) -> Option<String> {
        let last = self.recorded.last.as_ref()?;
        let path = FilePath::in_root(FRAMES, &last.file)?;

        Some(format!(
            "{}?at={}",
            path.served_at(),
            last.heard.as_millis()
        ))
    }

    pub(super) fn look_through_the_camera(&self) -> Option<String> {
        let look = self.camera()?.look.as_ref()?;
        let joint = if look.contains('?') { '&' } else { '?' };

        Some(format!("{look}{joint}at={}", self.looked.as_secs()))
    }

    pub(super) fn length_of(
        &self,
        film: &FilePath,
        modified: Option<Duration>,
    ) -> Option<Duration> {
        self.lengths
            .get(film)
            .filter(|(then, _)| *then == modified)
            .and_then(|(_, length)| *length)
    }

    pub(super) fn is_measured(&self, film: &FilePath, modified: Option<Duration>) -> bool {
        self.lengths
            .get(film)
            .is_some_and(|(then, _)| *then == modified)
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn is_served_by(&mut self, is_ours: bool) {
        if self.is_ours != is_ours {
            self.is_ours = is_ours;
            self.changed();
        }
    }

    pub(crate) fn want(&mut self, now: Duration) {
        self.is_used = true;
        self.look_again(now);
    }

    pub(crate) fn look_again(&mut self, now: Duration) {
        self.settings_look.again();
        self.recorded_look.again();
        self.cameras_look.again();

        if self.looked != now {
            self.looked = now;
            self.changed();
        }
    }

    pub(crate) fn try_again(&mut self) {
        if matches!(self.stage, Stage::Absent | Stage::Failed(_)) {
            self.stage = Stage::Unread;
            self.settings_look = Look::Due;
            self.changed();
        }
    }

    pub(crate) fn lost(&mut self) -> Vec<Waiting> {
        self.settings_look = Look::Due;
        self.recorded_look = Look::Due;
        self.cameras_look = Look::Due;
        self.render = None;

        if !self.is_known() {
            self.stage = Stage::Unread;
        }

        let callers = self.changes.lost();

        self.show();
        self.changed();
        callers
    }

    pub(crate) fn is_not_served(&mut self) {
        if self.stage != Stage::Absent {
            self.stage = Stage::Absent;
            self.changed();
        }
    }

    pub(crate) fn next_reading(&mut self) -> Option<Reading> {
        if !self.is_used || !matches!(self.stage, Stage::Unread | Stage::Read) {
            return None;
        }

        if self.settings_look.begin() {
            return Some(Reading::Settings);
        }

        if !self.is_known() {
            return None;
        }

        if self.recorded_look.begin() {
            return Some(if self.is_ours {
                Reading::Status
            } else {
                Reading::LastFrame
            });
        }

        self.cameras_look.begin().then_some(Reading::Cameras)
    }

    pub(crate) fn took_the_settings(&mut self, reply: Reply<TimelapseSettings>) {
        let before = self.stage.clone();

        self.settings_look.end();

        self.stage = match reply {
            Reply::Told(told) => {
                self.told = told;
                Stage::Read
            }

            Reply::NotServed => Stage::Absent,
            Reply::Failed(_) if self.is_known() => Stage::Read,
            Reply::Failed(words) => Stage::Failed(words),
        };
        self.show();

        if self.stage != before {
            self.changed();
        }
    }

    pub(crate) fn took_the_status(&mut self, reply: Reply<TimelapseStatus>, now: Duration) {
        self.recorded_look.end();

        let Reply::Told(status) = reply else {
            return;
        };

        let recorded = Recorded {
            is_recording: Some(status.is_recording),
            pictures: status.frames,
            missed: Some(status.missed_frames),
            waits_for_its_video: status.is_waiting_to_be_rendered,
            trouble: status.trouble,
            last: self.last_picture(status.last_frame, status.frames, now),
            print: status.print,
            is_known: true,
        };
        let render = status.render_progress.map(|percent| Render {
            percent: Some(percent),
        });

        if self.recorded != recorded || self.render != render {
            self.recorded = recorded;
            self.render = render;
            self.changed();
        }
    }

    pub(crate) fn took_the_last_picture(&mut self, reply: Reply<LastFrame>, now: Duration) {
        self.recorded_look.end();

        let Reply::Told(told) = reply else {
            return;
        };

        let file = (told.framecount > 0).then_some(told.lastframefile);
        let recorded = Recorded {
            pictures: told.framecount,
            last: self.last_picture(file, told.framecount, now),
            is_known: true,
            ..self.recorded.clone()
        };

        if self.recorded != recorded {
            self.recorded = recorded;
            self.changed();
        }
    }

    pub(crate) fn took_the_cameras(&mut self, reply: Reply<WebcamList>) {
        self.cameras_look.end();

        match reply {
            Reply::Told(list) => self.hold_the_cameras(&list.webcams),
            Reply::NotServed => self.hold_the_cameras(&[]),
            Reply::Failed(_) => {}
        }
    }

    pub(crate) fn hold_the_cameras(&mut self, webcams: &[Webcam]) {
        let cameras = webcams
            .iter()
            .filter(|webcam| webcam.enabled)
            .map(Camera::of)
            .collect();

        if self.cameras.as_ref() != Some(&cameras) {
            self.cameras = Some(cameras);
            self.changed();
        }
    }

    pub(crate) fn heard_of_a_picture(&mut self, picture: NewFrame, now: Duration) {
        if !self.is_used {
            return;
        }

        match picture {
            NewFrame::Success { frame, framefile } => {
                let begins_another = frame <= self.recorded.pictures;

                if begins_another || self.recorded.is_recording == Some(false) {
                    self.recorded_look.again();
                }

                self.recorded.pictures = frame;
                self.recorded.trouble = None;
                self.recorded.last = Some(LastPicture {
                    file: framefile,
                    heard: now,
                });
            }

            NewFrame::Error => {
                self.recorded.missed = Some(self.recorded.missed.unwrap_or_default() + 1);
                self.recorded_look.again();
            }
        }

        self.changed();
    }

    pub(crate) fn heard_of_a_render(&mut self, event: &RenderEvent) {
        let render = match event {
            RenderEvent::Started { .. } => Some(Render { percent: Some(0) }),

            RenderEvent::Running { progress, .. } => Some(Render {
                percent: progress.or(self.render.and_then(|render| render.percent)),
            }),

            RenderEvent::Success { .. }
            | RenderEvent::Skipped { .. }
            | RenderEvent::Error { .. } => {
                self.recorded_look.again();
                None
            }
        };

        if self.is_used && self.render != render {
            self.render = render;
            self.changed();
        }
    }

    pub(crate) fn heard_of_a_print(&mut self) {
        self.recorded_look.again();
    }

    pub(crate) fn follow_the_job(&mut self, is_printing: bool) -> bool {
        let has_changed = self.was_printing != is_printing;

        if has_changed {
            self.was_printing = is_printing;

            if self.is_used {
                self.recorded_look.again();
                self.changed();
            }
        }

        has_changed && self.is_used
    }

    pub(crate) fn change(&mut self, setting: &str, value: Value, waiting: Waiting) {
        self.changes.add(setting, value, waiting);
        self.show();
    }

    pub(crate) fn next_change(&mut self) -> Option<Map<String, Value>> {
        self.changes.begin_the_next()
    }

    pub(crate) fn change_was_answered(&mut self, told: Option<TimelapseSettings>) -> Vec<Waiting> {
        let callers = self.changes.is_answered();

        if let Some(told) = told {
            self.told = told;
        } else {
            self.settings_look.again();
        }

        self.recorded_look.again();
        self.show();
        callers
    }

    pub(crate) fn measured(
        &mut self,
        film: FilePath,
        modified: Option<Duration>,
        length: Option<Duration>,
    ) {
        self.lengths.insert(film, (modified, length));
        self.changed();
    }

    fn last_picture(
        &self,
        file: Option<String>,
        pictures: u32,
        now: Duration,
    ) -> Option<LastPicture> {
        let file = file.filter(|file| !file.is_empty())?;
        let known = self.recorded.last.as_ref().filter(|last| last.file == file);

        match known {
            Some(known) if self.recorded.pictures == pictures => Some(known.clone()),
            _ => Some(LastPicture { file, heard: now }),
        }
    }

    fn show(&mut self) {
        let shown = self.changes.over(&self.told);

        if self.shown != shown {
            self.shown = shown;
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}
