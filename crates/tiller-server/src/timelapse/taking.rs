use std::{convert::Infallible, time::Duration};

use bytes::Bytes;
use tiller_camera::{StandsReady, whole_picture};
use tiller_protocol::{
    Notification,
    calls::timelapse::{NewFrame, TimelapseEvent, TimelapseSettings},
};
use tokio::time::{Instant, sleep};

use super::{Asked, Due, TimelapseError, frames, macros, save_now};
use crate::{
    App,
    api_error::in_full,
    cameras::address::is_ours,
    files::Pace,
    webcams::{self, Fresh},
};

const FIRST: u32 = 1;

struct ReadyCamera {
    uid: String,
    _stands_ready: StandsReady,
}

pub async fn run(app: &App) -> Infallible {
    let work = app.timelapse();
    let mut stands_ready: Option<ReadyCamera> = None;

    loop {
        work.frame_is_due.notified().await;

        let settings = work.settings();

        let has_a_print = work.state.lock().print.is_some();

        stands_ready = if has_a_print && settings.enabled {
            have_the_camera_ready(app, &settings, stands_ready).await
        } else {
            None
        };

        let Some(due) = work.take_what_is_due() else {
            continue;
        };

        if due.frame == FIRST {
            save_now(app).await;
        }

        let taken = take(app, &settings, due).await;

        if let Err(error) = &taken {
            tracing::warn!(why = in_full(error), "a time-lapse misses a frame");
        }

        let event = match &taken {
            Ok(_) => NewFrame::Success {
                frame: due.frame,
                framefile: frames::path_of(due.recording, due.frame),
            },
            Err(_) => NewFrame::Error,
        };

        work.was_taken(due, &taken);
        notify(app, event);

        if due.is_called_by_macro {
            macros::let_the_head_go(app);
        }
    }
}

pub fn tell(app: &App, asked: Asked) {
    if asked == Asked::Missed {
        notify(app, NewFrame::Error);
    }
}

fn notify(app: &App, frame: NewFrame) {
    app.notify(&Notification::Timelapse {
        event: TimelapseEvent::NewFrame(frame),
    });
}

async fn take(app: &App, settings: &TimelapseSettings, due: Due) -> Result<u64, TimelapseError> {
    let limits = app.limits();

    sleep(Duration::from_secs_f64(
        settings.stream_delay_compensation.max(0.0),
    ))
    .await;

    let picture = picture_of_the_camera(app, settings).await?;
    let bytes = u64::try_from(picture.len()).unwrap_or(u64::MAX);

    app.files()
        .run(Pace::Quick, move |files| {
            files.keep(&frames::address_of(due.recording, due.frame)?, &picture)
        })
        .await?;

    if due.frame == limits.timelapse_frames {
        tracing::info!(frames = due.frame, "a time-lapse has all the frames it may");
    }

    Ok(bytes)
}

async fn picture_of_the_camera(
    app: &App,
    settings: &TimelapseSettings,
) -> Result<Bytes, TimelapseError> {
    let called = Instant::now();
    let known = webcams::all(app).await?;
    let largest = app.limits().cameras.picture_bytes;

    let camera = webcams::with_pictures(app, &known, &settings.camera).ok_or_else(|| {
        if settings.camera.is_empty() {
            TimelapseError::NoCamera
        } else {
            TimelapseError::CameraUnknown(settings.camera.clone())
        }
    })?;

    webcams::picture_of(app, camera, largest, Fresh::TakenAfter(called))
        .await
        .map(Bytes::from)
        .and_then(whole_picture)
        .ok_or_else(|| TimelapseError::NoPicture(camera.name.clone()))
}

async fn have_the_camera_ready(
    app: &App,
    settings: &TimelapseSettings,
    before: Option<ReadyCamera>,
) -> Option<ReadyCamera> {
    let known = webcams::all(app).await.ok()?;
    let camera = webcams::with_pictures(app, &known, &settings.camera)
        .filter(|camera| is_ours(&camera.snapshot_url))?;

    if let Some(ready) = before.filter(|ready| ready.uid == camera.uid) {
        return Some(ready);
    }

    Some(ReadyCamera {
        uid: camera.uid.clone(),
        _stands_ready: app.cameras().engine().stay_ready(&camera.uid).ok()?,
    })
}
