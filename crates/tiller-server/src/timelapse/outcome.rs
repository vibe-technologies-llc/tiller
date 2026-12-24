use tiller_protocol::{
    Notification,
    calls::timelapse::{RenderEvent, TimelapseEvent},
};
use tokio::sync::broadcast::error::RecvError;

use super::TimelapseError;
use crate::App;

const NO_FRAMES: &str = "no frames to render, skip";
const IS_RUNNING: &str = "render is already running";
const ONCE_IT_IS_OVER: &str = "the video is made once the print is over";

pub enum Answer {
    Now(RenderEvent),
    Once { recording: u64, renders_before: u64 },
}

pub fn ask_for_the_video(app: &App) -> Answer {
    let answer = app.timelapse().ask_for_the_video();

    if let Answer::Now(event) = &answer {
        tell(app, event.clone());
    }

    answer
}

pub async fn render_as_asked(app: &App) -> RenderEvent {
    let mut outcomes = app.timelapse().outcomes.subscribe();

    let (wanted, before) = match ask_for_the_video(app) {
        Answer::Now(event) => return event,

        Answer::Once {
            recording,
            renders_before,
        } => (recording, renders_before),
    };

    loop {
        match outcomes.recv().await {
            Ok(outcome) if outcome.recording == wanted && outcome.render > before => {
                return outcome.event;
            }

            Ok(_) | Err(RecvError::Lagged(_)) => {}

            Err(RecvError::Closed) => {
                return RenderEvent::Skipped {
                    msg: TimelapseError::APrintBegan.to_string(),
                };
            }
        }
    }
}

pub fn tell(app: &App, event: RenderEvent) {
    app.notify(&Notification::Timelapse {
        event: TimelapseEvent::Render(event),
    });
}

impl super::Timelapse {
    fn ask_for_the_video(&self) -> Answer {
        let mut state = self.state.lock();

        let has_a_print = state.print.is_some();
        let renders_before = state.renders_begun;
        let rendered = state.progress.map(|progress| progress.recording);

        let Some(recording) = state
            .recordings
            .last_mut()
            .filter(|recording| recording.frames > 0)
        else {
            return Answer::Now(RenderEvent::Skipped {
                msg: NO_FRAMES.to_owned(),
            });
        };

        if rendered == Some(recording.id) {
            return Answer::Now(RenderEvent::Running {
                progress: None,
                msg: Some(IS_RUNNING.to_owned()),
            });
        }

        recording.is_wanted = true;
        recording.times_cut_short = 0;

        let id = recording.id;

        drop(state);
        self.must_be_saved.notify_one();
        self.render_is_due.notify_one();

        if has_a_print {
            Answer::Now(RenderEvent::Skipped {
                msg: ONCE_IT_IS_OVER.to_owned(),
            })
        } else {
            Answer::Once {
                recording: id,
                renders_before,
            }
        }
    }
}
