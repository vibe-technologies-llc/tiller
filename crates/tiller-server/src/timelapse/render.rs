use std::{
    convert::Infallible,
    thread::available_parallelism,
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use tiller_camera::{Film, Turned, encoders_for_a_film};
use tiller_files::{Destination, RelativePath, Upload};
use tiller_protocol::calls::{
    cameras::Encoder,
    timelapse::{FailedRender, RenderEvent, RenderedWith, TimelapseSettings},
    webcams::Webcam,
};
use tokio::time::{Instant, sleep};

use super::{
    Outcome, Progress, ROOT, TimelapseError, frames, naming,
    outcome::tell,
    packing::{ENDING as FRAMES, pack_frames_of},
    recording::Recording,
    save_now,
};
use crate::{
    ApiError, App,
    api_error::in_full,
    components::announce,
    files::Pace,
    print::{klippers_beside_ours, refuse_if_one_prints},
    webcams,
};

const VIDEO: &str = ".mp4";
const PREVIEW: &str = ".jpg";
const PROGRAM: &str = "ffmpeg";
const NEARLY_DONE: u32 = 99;
const A_START_IS_SEEN_WITHIN: Duration = Duration::from_millis(250);

struct Task {
    recording: Recording,
    settings: TimelapseSettings,
    numbers: Vec<u32>,
    turned: Turned,
    camera: Option<Webcam>,
}

impl Task {
    fn rendered_with(&self) -> RenderedWith {
        RenderedWith {
            framerate: self.frame_rate(),
            crf: self.settings.constant_rate_factor,
            pixelformat: self.settings.pixelformat.clone(),
        }
    }

    fn frame_rate(&self) -> u32 {
        self.settings
            .frame_rate_for(u32::try_from(self.numbers.len()).unwrap_or(u32::MAX))
    }

    fn frames_of_the_video(&self) -> u32 {
        u32::try_from(self.numbers.len())
            .unwrap_or(u32::MAX)
            .saturating_add(self.settings.duplicatelastframe)
    }
}

struct Video {
    upload: Upload,
    last: Bytes,
}

pub async fn run(app: &App) -> Infallible {
    let work = app.timelapse();

    loop {
        let next = work.state.lock().next_to_render();

        let Some(recording) = next else {
            work.render_is_due.notified().await;
            continue;
        };

        until_nothing_prints(app).await;
        sleep(app.limits().rest_before_a_render).await;

        if !prints_nothing(app).await {
            continue;
        }

        let render_number = {
            let mut state = work.state.lock();

            state.renders_begun += 1;
            state.renders_begun
        };

        let outcome = tokio::select! {
            biased;
            () = until_a_print_begins(app) => Err(TimelapseError::APrintBegan.into()),
            outcome = render(app, &recording) => outcome,
        };

        conclude(app, &recording, render_number, outcome).await;
    }
}

async fn conclude(
    app: &App,
    recording: &Recording,
    render: u64,
    outcome: Result<RenderEvent, Failure>,
) {
    let work = app.timelapse();
    let id = recording.id;

    let event = match outcome {
        Ok(event) => {
            work.forget(id);
            work.state.lock().trouble = None;

            event
        }

        Err(Failure { error, .. }) if matches!(*error, TimelapseError::APrintBegan) => {
            tracing::info!(video = recording.file_name(), "{error}");
            work.change_recording(id, |recording| recording.times_cut_short = 0);

            RenderEvent::Skipped {
                msg: error.to_string(),
            }
        }

        Err(Failure { error, attempt }) => {
            let why = in_full(&error);

            tracing::warn!(
                why,
                video = recording.file_name(),
                "a time-lapse was not made"
            );
            work.change_recording(id, |recording| {
                recording.is_wanted = false;
                recording.times_cut_short = 0;
            });
            work.state.lock().trouble = Some(why.clone());

            RenderEvent::Error {
                msg: format!("The time-lapse was not made: {why}"),
                attempt: attempt.map(|attempt| FailedRender {
                    framecount: attempt.framecount,
                    settings: attempt.settings,
                    cmd: PROGRAM.to_owned(),
                    cmdresponse: why,
                }),
            }
        }
    };

    work.state.lock().progress = None;
    save_now(app).await;
    tell(app, event.clone());

    let _nobody_waits_for_it = work.outcomes.send(Outcome {
        recording: id,
        render,
        event,
    });
}

struct Attempt {
    framecount: u32,
    settings: RenderedWith,
}

struct Failure {
    error: Box<TimelapseError>,
    attempt: Option<Box<Attempt>>,
}

impl<E: Into<TimelapseError>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self {
            error: Box::new(error.into()),
            attempt: None,
        }
    }
}

async fn render(app: &App, recording: &Recording) -> Result<RenderEvent, Failure> {
    let work = app.timelapse();
    let id = recording.id;

    if recording.times_cut_short >= app.limits().timelapse_cut_short {
        return Err(TimelapseError::CutShortTooOften(recording.times_cut_short).into());
    }

    work.state.lock().progress = Some(Progress {
        recording: id,
        percent: 0,
    });
    work.change_recording(id, |recording| recording.times_cut_short += 1);
    save_now(app).await;
    app.cameras()
        .engine()
        .programs()
        .ffmpeg()
        .map_err(TimelapseError::from)?;

    let task = task_of(app, recording).await?;
    let framecount = task.frames_of_the_video();

    tell(
        app,
        RenderEvent::Started {
            framecount,
            settings: task.rendered_with(),
        },
    );

    let video = film(app, &task).await.map_err(|error| Failure {
        error: Box::new(error),
        attempt: Some(Box::new(Attempt {
            framecount,
            settings: task.rendered_with(),
        })),
    })?;

    put_away(app, &task, video, framecount)
        .await
        .map_err(Failure::from)
}

async fn task_of(app: &App, recording: &Recording) -> Result<Task, TimelapseError> {
    let settings = TimelapseSettings::clone(&app.timelapse().settings());
    let id = recording.id;

    let found = app
        .files()
        .run(Pace::Long, move |files| frames::of(files, id))
        .await?;
    let known = webcams::all(app).await?;
    let camera = webcams::with_pictures(app, &known, &settings.camera).cloned();

    let turned = camera.as_ref().map_or_default(|camera| Turned {
        rotation: camera.rotation,
        flip_horizontal: camera.flip_horizontal,
        flip_vertical: camera.flip_vertical,
    });

    Ok(Task {
        recording: recording.clone(),
        settings,
        numbers: found.numbers,
        turned,
        camera,
    })
}

async fn film(app: &App, task: &Task) -> Result<Video, TimelapseError> {
    let engine = app.cameras().engine();
    let first = first_frame(app, task).await?;

    let offers = engine.trials().find_out(false).await?;
    let asked = task
        .camera
        .as_ref()
        .and_then(|camera| engine.settings_in_use(&camera.uid));

    let encoders = encoders_for_a_film(asked.as_ref().map(|settings| &settings.video), &offers);

    let mut failed = TimelapseError::NoEncoder;

    for encoder in encoders {
        let name = encoder.0;

        match film_with(app, task, &first, encoder).await {
            Err(TimelapseError::Camera(error)) => {
                tracing::warn!(encoder = ?name, why = in_full(&error), "an encoder made no video");
                failed = error.into();
            }

            done => return done,
        }
    }

    Err(failed)
}

async fn first_frame(app: &App, task: &Task) -> Result<Bytes, TimelapseError> {
    for number in &task.numbers {
        if let Some(frame) = frame_of(app, task.recording.id, *number).await? {
            return Ok(frame);
        }
    }

    Err(TimelapseError::NoReadableFrame)
}

async fn frame_of(app: &App, recording: u64, number: u32) -> Result<Option<Bytes>, ApiError> {
    app.files()
        .run(Pace::Quick, move |files| {
            frames::read(files, recording, number)
        })
        .await
}

async fn film_with(
    app: &App,
    task: &Task,
    first: &Bytes,
    encoder: (Encoder, Option<String>),
) -> Result<Video, TimelapseError> {
    let bounds = &app.limits().cameras;
    let programs = app.cameras().engine().programs();
    let cores = available_parallelism().map_or(1, usize::from);
    let film = Film::of(
        first,
        encoder,
        task.turned,
        task.frame_rate(),
        task.settings.constant_rate_factor,
        cores,
    )?;

    let upload = app
        .files()
        .run(Pace::Quick, |files| {
            files.receive(ROOT, &RelativePath::default())
        })
        .await?;

    let mut filming = film.begin(programs, &upload.path())?;
    let mut last = first.clone();
    let mut done = 0;

    for number in &task.numbers {
        upload.refuse_without_room().map_err(ApiError::from)?;

        if let Some(frame) = frame_of(app, task.recording.id, *number).await? {
            filming.add(&frame, bounds).await?;
            last = frame;
        }

        done += 1;
        progresses(app, task, done);
    }

    for _ in 0..task.settings.duplicatelastframe {
        filming.add(&last, bounds).await?;
        done += 1;
        progresses(app, task, done);
    }

    filming.finish(bounds).await?;

    Ok(Video { upload, last })
}

fn progresses(app: &App, task: &Task, done: u32) {
    let all = u64::from(task.frames_of_the_video().max(1));
    let percent = u32::try_from(u64::from(done) * 100 / all)
        .unwrap_or(NEARLY_DONE)
        .min(NEARLY_DONE);

    let now = Progress {
        recording: task.recording.id,
        percent,
    };
    let before = app.timelapse().state.lock().progress.replace(now);

    if before != Some(now) {
        tell(
            app,
            RenderEvent::Running {
                progress: Some(percent),
                msg: None,
            },
        );
    }
}

async fn put_away(
    app: &App,
    task: &Task,
    video: Video,
    framecount: u32,
) -> Result<RenderEvent, TimelapseError> {
    let print = task.recording.file_name();
    let moment = naming::local(SystemTime::now());

    let wanted = naming::name_of(print, &task.settings, &moment);

    let name = app
        .files()
        .run(Pace::Quick, move |files| {
            naming::free_name(files, &wanted, &[VIDEO, PREVIEW, FRAMES])
        })
        .await?;
    let previewimage = if task.settings.previewimage {
        keep_the_preview(app, task, &name, video.last).await
    } else {
        None
    };

    let filename = format!("{name}{VIDEO}");

    arrive(app, video.upload, &filename).await?;

    if task.settings.saveframes
        && let Err(error) = pack_frames_of(app, task.recording.id, &format!("{name}{FRAMES}")).await
    {
        tracing::warn!(why = in_full(&error), "the frames were not packed");
    }

    let missed = match task.recording.missed {
        0 => String::new(),
        1 => ", 1 frame is missing".to_owned(),
        missed => format!(", {missed} frames are missing"),
    };

    Ok(RenderEvent::Success {
        framecount,
        msg: format!("Rendering Video successful: {filename}{missed}"),
        filename,
        printfile: print.to_owned(),
        previewimage,
    })
}

async fn keep_the_preview(app: &App, task: &Task, name: &str, last: Bytes) -> Option<String> {
    let bounds = &app.limits().cameras;
    let filename = format!("{name}{PREVIEW}");

    let kept = async {
        let turned = app
            .cameras()
            .engine()
            .programs()
            .turn(last, task.turned, bounds)
            .await?;

        let upload = app
            .files()
            .run(Pace::Quick, move |files| {
                let mut upload = files.receive(ROOT, &RelativePath::default())?;

                upload.write(&turned)?;

                Ok(upload)
            })
            .await?;

        arrive(app, upload, &filename).await?;

        Ok::<_, TimelapseError>(())
    };

    kept.await
        .inspect_err(|error| tracing::warn!(why = in_full(error), "a video has no preview"))
        .ok()
        .map(|()| filename.clone())
}

async fn arrive(app: &App, upload: Upload, name: &str) -> Result<(), ApiError> {
    let destination = Destination {
        root: ROOT.to_owned(),
        folder: RelativePath::default(),
        name: RelativePath::parse(name)?,
        checksum: None,
    };

    let received = app
        .files()
        .run(Pace::Long, move |_| upload.finish(&destination))
        .await?;

    announce(app, received.file);

    Ok(())
}

async fn until_nothing_prints(app: &App) {
    let mut snapshots = app.klippy().watch();
    let mut let_go = app.print().watch_what_is_let_go();

    loop {
        while app.print().current().is_some() {
            tokio::select! {
                _ = snapshots.changed() => {}
                _ = let_go.changed() => {}
            }
        }

        if prints_nothing(app).await {
            return;
        }

        sleep(app.limits().look_for_a_print_beside_every).await;
    }
}

async fn prints_nothing(app: &App) -> bool {
    app.print().current().is_none()
        && app.print().refuse_if_on().await.is_ok()
        && nothing_prints_beside(app).await
}

async fn nothing_prints_beside(app: &App) -> bool {
    match klippers_beside_ours(app).await {
        Ok(klippers) => refuse_if_one_prints(app, &klippers).await.is_ok(),
        Err(_) => true,
    }
}

async fn until_a_print_begins(app: &App) {
    let every = app.limits().look_for_a_print_beside_every;
    let mut snapshots = app.klippy().watch();
    let mut look_beside_at = Instant::now() + every;

    while app.print().current().is_none() {
        tokio::select! {
            _ = snapshots.changed() => {}
            () = sleep(A_START_IS_SEEN_WITHIN) => {}
        }

        if look_beside_at <= Instant::now() {
            if !nothing_prints_beside(app).await {
                return;
            }

            look_beside_at = Instant::now() + every;
        }
    }
}
