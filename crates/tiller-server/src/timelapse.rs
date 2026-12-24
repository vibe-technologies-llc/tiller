mod error;
mod frames;
mod macros;
mod naming;
mod outcome;
mod packing;
mod recording;
mod render;
mod settings;
mod shutter;
mod taking;
mod watching;

use std::{collections::BTreeSet, convert::Infallible, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Map, Value};
use tiller_protocol::calls::timelapse::{
    LastFrame, RenderEvent, TimelapseSettings, TimelapseStatus,
};
use tiller_store::{Ending, Job, Store};
use tokio::{
    sync::{Notify, broadcast, watch},
    time::{Instant, sleep},
};

pub use self::{
    error::TimelapseError,
    frames::ROOT as FRAMES,
    outcome::render_as_asked,
    packing::pack,
    settings::{KEY, NAMESPACE, as_a_setting},
};
use self::{
    recording::Recording,
    shutter::{Moment, Shutter},
};
use crate::{ApiError, App, Limits, api_error::in_full, files::Pace, webcams};

pub const ROOT: &str = "timelapse";

const OUTCOMES_WAITING: usize = 16;

struct Print {
    job: Job,
    shutter: Shutter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Due {
    recording: u64,
    frame: u32,
    is_called_by_macro: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Progress {
    recording: u64,
    percent: u32,
}

#[derive(Clone, Debug)]
struct Outcome {
    recording: u64,
    render: u64,
    event: RenderEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Comes,
    Missed,
    NotWanted,
}

#[derive(Default)]
struct State {
    recordings: Vec<Recording>,
    print: Option<Print>,
    due: Option<Due>,
    taking: Option<u64>,
    progress: Option<Progress>,
    trouble: Option<String>,
    is_packing: bool,
    renders_begun: u64,
}

impl State {
    fn recording(&mut self, id: u64) -> Option<&mut Recording> {
        self.recordings
            .iter_mut()
            .find(|recording| recording.id == id)
    }

    fn of_the_print(&self) -> Option<&Recording> {
        self.print.as_ref()?;

        self.recordings
            .last()
            .filter(|recording| !recording.is_over)
    }

    fn begin_recording_if_none_is_on(&mut self) -> Option<u64> {
        if let Some(recording) = self.of_the_print() {
            return Some(recording.id);
        }

        let job = self.print.as_ref()?.job.clone();
        let rendered = self.progress.map(|progress| progress.recording);
        let id = self
            .recordings
            .iter()
            .map(|recording| recording.id)
            .max()
            .unwrap_or(0)
            + 1;

        self.recordings
            .retain(|recording| recording.is_wanted || rendered == Some(recording.id));
        self.recordings.push(Recording::of(id, job));

        Some(id)
    }

    fn next_to_render(&self) -> Option<Recording> {
        self.recordings
            .iter()
            .find(|recording| recording.waits_for_its_video() && self.taking != Some(recording.id))
            .cloned()
    }
}

pub struct Timelapse {
    settings: watch::Sender<Arc<TimelapseSettings>>,
    state: Mutex<State>,
    frame_is_due: Notify,
    render_is_due: Notify,
    clock_is_set: Notify,
    must_be_saved: Notify,
    must_be_swept: Notify,
    outcomes: broadcast::Sender<Outcome>,
}

impl Timelapse {
    pub fn open(store: &Store) -> Self {
        Self {
            settings: watch::Sender::new(Arc::new(settings::kept_in(store))),
            state: Mutex::new(State {
                recordings: recording::kept_in(store),
                ..State::default()
            }),
            frame_is_due: Notify::new(),
            render_is_due: Notify::new(),
            clock_is_set: Notify::new(),
            must_be_saved: Notify::new(),
            must_be_swept: Notify::new(),
            outcomes: broadcast::Sender::new(OUTCOMES_WAITING),
        }
    }

    pub fn follow(&self, store: &Store) {
        self.settings
            .send_replace(Arc::new(settings::kept_in(store)));
    }

    pub fn follow_a_restore(&self, store: &Store) {
        self.follow(store);
        self.must_be_saved.notify_one();
    }

    fn settings(&self) -> Arc<TimelapseSettings> {
        self.settings.borrow().clone()
    }

    pub fn last_frame(&self) -> LastFrame {
        let state = self.state.lock();

        state
            .recordings
            .last()
            .filter(|recording| recording.frames > 0)
            .map_or_default(|recording| LastFrame {
                framecount: recording.frames,
                lastframefile: frames::path_of(recording.id, recording.frames),
            })
    }

    pub fn status(&self) -> TimelapseStatus {
        let state = self.state.lock();
        let last = state.recordings.last();

        TimelapseStatus {
            print: last.map(|recording| recording.job.file.clone()),
            is_recording: state.of_the_print().is_some() && self.settings.borrow().enabled,
            frames: last.map_or(0, |recording| recording.frames),
            missed_frames: last.map_or(0, |recording| recording.missed),
            last_frame: last
                .filter(|recording| recording.frames > 0)
                .map(|recording| frames::path_of(recording.id, recording.frames)),
            is_waiting_to_be_rendered: state.recordings.iter().any(Recording::waits_for_its_video),
            render_progress: state.progress.map(|progress| progress.percent),
            trouble: state.trouble.clone(),
        }
    }

    fn job_left_open(&self) -> Option<Job> {
        self.state
            .lock()
            .recordings
            .last()
            .filter(|recording| !recording.is_over)
            .map(|recording| recording.job.clone())
    }

    fn a_print_is_on(&self, job: Job, has_just_begun: bool) {
        let mut state = self.state.lock();

        if let Some(print) = &mut state.print {
            print.job = job;
            return;
        }

        let left_open = state
            .recordings
            .last()
            .filter(|recording| !recording.is_over)
            .map(|recording| recording.is_called_by_macro);

        state.print = Some(Print {
            job,
            shutter: if has_just_begun {
                Shutter::of_a_print_that_begins()
            } else {
                Shutter::of_a_print_under_way(left_open.unwrap_or_default())
            },
        });
        drop(state);
        self.frame_is_due.notify_one();
    }

    fn a_print_ended(&self, how: Ending) {
        let settings = self.settings();
        let mut state = self.state.lock();

        state.print = None;

        if let Some(recording) = state
            .recordings
            .last_mut()
            .filter(|recording| !recording.is_over)
        {
            recording.is_over = true;
            recording.is_wanted |= how == Ending::Completed && settings.autorender;
            self.must_be_saved.notify_one();
        }

        drop(state);
        self.frame_is_due.notify_one();
        self.render_is_due.notify_one();
    }

    fn next_tick(&self) -> Option<Instant> {
        self.state.lock().print.as_ref()?.shutter.next_tick()
    }

    fn look(&self, moment: Moment, limits: &Limits) -> Asked {
        let settings = self.settings();
        let mut state = self.state.lock();

        let is_due = state
            .print
            .as_mut()
            .is_some_and(|print| print.shutter.is_due(&settings, moment));

        if !is_due {
            return Asked::NotWanted;
        }

        self.ask_for_a_frame(&mut state, limits, false)
    }

    fn is_called_by_macro(&self, by_the_clock: bool, limits: &Limits) -> Asked {
        let settings = self.settings();
        let mut state = self.state.lock();

        let Some(print) = &mut state.print else {
            return Asked::NotWanted;
        };

        let counts = print.shutter.is_called(&settings, by_the_clock);
        let is_called_by_macro = print.shutter.is_called_by_macro();

        if !counts {
            return Asked::NotWanted;
        }

        let asked = self.ask_for_a_frame(&mut state, limits, true);

        if let Some(recording) = state.recordings.last_mut()
            && recording.is_called_by_macro != is_called_by_macro
        {
            recording.is_called_by_macro = is_called_by_macro;
            self.must_be_saved.notify_one();
        }

        asked
    }

    fn set_the_clock(&self, every: Option<Duration>) {
        if let Some(print) = &mut self.state.lock().print {
            match every {
                Some(every) => print.shutter.start_the_clock(every),
                None => print.shutter.stop_the_clock(),
            }
        }

        self.clock_is_set.notify_one();
    }

    fn ask_for_a_frame(
        &self,
        state: &mut State,
        limits: &Limits,
        is_called_by_macro: bool,
    ) -> Asked {
        let before = state.recordings.len();
        let last = state.recordings.last().map(|recording| recording.id);

        let Some(id) = state.begin_recording_if_none_is_on() else {
            return Asked::NotWanted;
        };

        if last != Some(id) {
            self.must_be_saved.notify_one();
        }

        if state.recordings.len() <= before {
            self.must_be_swept.notify_one();
        }

        let is_busy = state.due.is_some() || state.taking.is_some();
        let all_bytes = state
            .recordings
            .iter()
            .fold(0_u64, |sum, recording| sum.saturating_add(recording.bytes));

        let Some(recording) = state.recording(id) else {
            return Asked::NotWanted;
        };

        let full = if recording.frames >= limits.timelapse_frames {
            Some(TimelapseError::TooManyFrames(limits.timelapse_frames))
        } else if all_bytes >= limits.timelapse_bytes {
            Some(TimelapseError::TooManyBytes(limits.timelapse_bytes))
        } else {
            None
        };

        if is_busy || full.is_some() {
            recording.missed += 1;

            if let Some(full) = full {
                state.trouble = Some(full.to_string());
            }

            return Asked::Missed;
        }

        let frame = recording.frames + 1;

        state.due = Some(Due {
            recording: id,
            frame,
            is_called_by_macro,
        });
        self.frame_is_due.notify_one();

        Asked::Comes
    }

    fn take_what_is_due(&self) -> Option<Due> {
        let mut state = self.state.lock();

        let due = state.due.take();

        state.taking = due.map(|due| due.recording);

        due
    }

    fn was_taken(&self, due: Due, taken: &Result<u64, TimelapseError>) {
        let mut state = self.state.lock();

        state.taking = None;
        state.trouble = taken.as_ref().err().map(|error| in_full(error));

        if let Some(recording) = state.recording(due.recording) {
            if let Ok(bytes) = taken {
                recording.frames = due.frame;
                recording.bytes += bytes;
            } else {
                recording.missed += 1;
                self.must_be_saved.notify_one();
            }
        }

        drop(state);
        self.render_is_due.notify_one();
    }

    fn forget(&self, id: u64) {
        self.state
            .lock()
            .recordings
            .retain(|recording| recording.id != id);
        self.must_be_saved.notify_one();
        self.must_be_swept.notify_one();
    }

    fn change_recording(&self, id: u64, change: impl FnOnce(&mut Recording)) {
        if let Some(recording) = self.state.lock().recording(id) {
            change(recording);
        }

        self.must_be_saved.notify_one();
    }
}

pub async fn settings_as_told(app: &App) -> Result<TimelapseSettings, ApiError> {
    let settings = app.timelapse().settings();
    let known = webcams::all(app).await?;

    let camera = webcams::with_pictures(app, &known, &settings.camera);

    Ok(settings::as_told(&settings, camera))
}

pub async fn change_settings(
    app: &App,
    asked: Map<String, Value>,
) -> Result<TimelapseSettings, ApiError> {
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let work = shared.timelapse();
            let changed = settings::change(store, &work.settings(), asked)?;

            work.settings.send_replace(Arc::new(changed));

            Ok(())
        })
        .await?;

    settings_as_told(app).await
}

pub async fn run(app: &App) -> Infallible {
    take_stock(app).await;

    tokio::select! {
        never = watching::follow_the_printer(app) => never,
        never = macros::hear(app) => never,
        never = macros::keep_told(app) => never,
        never = taking::run(app) => never,
        never = Box::pin(render::run(app)) => never,
        never = save(app) => never,
        never = sweep(app) => never,
    }
}

async fn take_stock(app: &App) {
    let recordings = known_recordings(app).into_iter().collect::<Vec<_>>();

    let found = app
        .files()
        .run(Pace::Long, move |files| {
            recordings
                .into_iter()
                .map(|id| Ok((id, frames::of(files, id)?)))
                .collect::<Result<Vec<_>, _>>()
        })
        .await
        .inspect_err(|error| tracing::warn!(%error, "the frames kept were not counted"))
        .unwrap_or_default();

    let work = app.timelapse();

    {
        let mut state = work.state.lock();

        for (id, frames) in found {
            if let Some(recording) = state.recording(id) {
                recording.frames = frames.numbers.last().copied().unwrap_or(0);
                recording.bytes = frames.bytes;
            }
        }

        state
            .recordings
            .retain(|recording| !recording.is_over || recording.frames > 0);
    }

    work.must_be_swept.notify_one();
    work.render_is_due.notify_one();
}

fn known_recordings(app: &App) -> BTreeSet<u64> {
    let state = app.timelapse().state.lock();

    state
        .recordings
        .iter()
        .map(|recording| recording.id)
        .collect()
}

async fn save_now(app: &App) {
    let shared = app.clone();

    let saved = app
        .store()
        .write(move |store| {
            let recordings = shared.timelapse().state.lock().recordings.clone();

            Ok(recording::keep(store, &recordings)?)
        })
        .await;

    if let Err(error) = saved {
        tracing::warn!(%error, "which frames are kept was not saved");
        sleep(app.limits().save_again_after).await;
        app.timelapse().must_be_saved.notify_one();
    }
}

async fn save(app: &App) -> Infallible {
    loop {
        app.timelapse().must_be_saved.notified().await;
        save_now(app).await;
    }
}

async fn sweep(app: &App) -> Infallible {
    let work = app.timelapse();

    loop {
        work.must_be_swept.notified().await;

        let shared = app.clone();
        let swept = app
            .files()
            .run(Pace::Long, move |files| {
                let known = known_recordings(&shared).into_iter().collect::<Vec<_>>();

                frames::sweep_all_but(files, &known)
            })
            .await;

        match swept {
            Ok(0) => {}
            Ok(swept) => tracing::info!(swept, "removed frames nobody needs any more"),
            Err(error) => tracing::warn!(%error, "old frames were not removed"),
        }
    }
}
