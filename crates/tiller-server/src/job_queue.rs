mod halt;
mod kept;
mod queue;

use parking_lot::Mutex;
use tiller_config::JobQueueSection;
use tiller_files::RelativePath;
use tiller_protocol::{KlippyState, Notification, calls::job_queue::QueueState};
use tokio::sync::Notify;
use uuid::Uuid;

use self::queue::{Job, News};
pub use self::{
    halt::Halt,
    kept::{jobs_kept_in, keep_saved, save},
    queue::{Cause, Load, Printer, Queue},
};
use crate::{
    ApiError, App,
    files::Pace,
    notices::{self, Happening},
    print::{CurrentPrint, PrintStage, command_printing},
};

#[derive(Debug)]
pub struct JobQueue {
    queue: Mutex<Queue>,
    turn: tokio::sync::Mutex<()>,
    changed: Notify,
    on_disk: Mutex<Option<Vec<Job>>>,
    is_to_be_saved: Notify,
}

impl JobQueue {
    pub fn new(section: &JobQueueSection, most: usize, kept: Vec<Job>) -> Self {
        Self {
            on_disk: Mutex::new(Some(kept.clone())),
            queue: Mutex::new(Queue::new(section, most, kept)),
            turn: tokio::sync::Mutex::default(),
            changed: Notify::new(),
            is_to_be_saved: Notify::new(),
        }
    }

    pub async fn has_changed(&self) {
        self.changed.notified().await;
    }
}

pub fn look_at<T>(app: &App, look: impl FnOnce(&Queue) -> T) -> T {
    look(&app.job_queue().queue.lock())
}

pub fn change<T>(app: &App, change: impl FnOnce(&mut Queue) -> T) -> T {
    let mut queue = app.job_queue().queue.lock();

    let changed = change(&mut queue);

    for news in queue.take_news() {
        match news {
            News::Changed(change) => {
                tracing::info!(action = ?change.action, state = ?change.queue_state, "the job queue changed");
                app.notify(&Notification::JobQueueChanged { change });
            }

            News::Halted(why) => {
                tracing::warn!(why, "the job queue paused");
                app.tell_console(format!(
                    "// Job queue paused: {}",
                    why.replace('\n', "\n// ")
                ));
                notices::tell(app, Happening::QueueWaits { why });
            }
        }
    }

    app.job_queue().changed.notify_one();
    app.job_queue().is_to_be_saved.notify_one();

    changed
}

pub async fn change_in_turn<T>(app: &App, work: impl FnOnce(&mut Queue) -> T) -> T {
    let _turn = app.job_queue().turn.lock().await;

    change(app, work)
}

pub fn halt(app: &App, why: &Halt) {
    let is_a_print_on = app.print().current().is_some();

    change(app, |queue| queue.halt(why, is_a_print_on));
}

pub fn halt_if_loading(app: &App, why: &Halt) {
    change(app, |queue| {
        if queue.state() == QueueState::Loading {
            queue.halt(why, false);
        }
    });
}

pub async fn enqueue(
    app: &App,
    names: Vec<String>,
    reset: bool,
    user: Option<String>,
) -> Result<(), ApiError> {
    let _turn = app.job_queue().turn.lock().await;
    let most = app.limits().queued_jobs;

    if names.len() > most {
        return Err(ApiError::JobQueueFull(most));
    }

    let files = names
        .iter()
        .map(|name| {
            let file = RelativePath::parse(name)?;

            command_printing(&file)?;

            Ok(file)
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

    let found = app
        .files()
        .run(Pace::Quick, move |known| {
            files
                .into_iter()
                .map(|file| Ok((known.gcode_version(&file)?, file)))
                .collect::<Result<Vec<_>, _>>()
        })
        .await?;

    let now = app.host().now().unix;
    let is_a_job_queued = !found.is_empty();
    let jobs = found
        .into_iter()
        .zip(names)
        .map(|((version, file), name)| {
            Ok(Job {
                id: format!("{:016X}", Uuid::new_v4().as_u64_pair().0),
                file,
                version: version.ok_or(ApiError::FileToQueueMissing(name))?,
                user: user.clone(),
                added: now,
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;

    change(app, |queue| {
        let a_print_goes_on = what_the_printer_does(app) == Printer::Busy;

        queue.add(jobs, reset, a_print_goes_on, now)
    })?;

    if is_a_job_queued {
        app.power().a_job_is_queued();
    }

    Ok(())
}

pub fn what_the_printer_does(app: &App) -> Printer {
    let print = app.print().current();

    match print.map(|CurrentPrint { stage, .. }| stage) {
        Some(PrintStage::Starting | PrintStage::Printing | PrintStage::Paused) => Printer::Busy,
        Some(PrintStage::NotKnownYet | PrintStage::OutOfReach) => Printer::PerhapsPrinting,

        None if app.firmware().read(|snapshot| snapshot.state) == KlippyState::Ready => {
            Printer::Idle
        }

        None => Printer::Away,
    }
}
