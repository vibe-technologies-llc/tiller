mod from_macros;
mod loading;

use std::{convert::Infallible, future::pending};

use futures_util::FutureExt as _;
use tiller_firmware::{FirmwareError, FirmwareEvent};
use tiller_protocol::{
    Call, KlippyState,
    calls::job_queue::{
        GetJobQueue, GetQueuePeople, JobQueueStatus, JumpJobQueue, OrderJobQueue, PauseJobQueue,
        QueueJobs, QueuePeople, QueueState, StartJobQueue, UnqueueJobs,
    },
    objects::JobState,
};
use tiller_store::Ending;

use self::loading::Loading;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route, access,
    job_queue::{self, Halt, Queue},
    params::{NoParams, ParamsError},
    print::{
        Sight,
        recorder::{Entry, Recorder, Step},
    },
};

const JOB: &str = "/server/job_queue/job";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetJobQueue::METHOD,
        Some(Route::get("/server/job_queue/status")),
        status,
    )?;
    registry.add(QueueJobs::METHOD, Some(Route::post(JOB)), post_job)?;
    registry.add(UnqueueJobs::METHOD, Some(Route::delete(JOB)), delete_job)?;
    registry.add(
        PauseJobQueue::METHOD,
        Some(Route::post("/server/job_queue/pause")),
        pause,
    )?;
    registry.add(
        StartJobQueue::METHOD,
        Some(Route::post("/server/job_queue/start")),
        start_when_asked,
    )?;
    registry.add(
        JumpJobQueue::METHOD,
        Some(Route::post("/server/job_queue/jump")),
        jump,
    )?;
    registry.add(
        OrderJobQueue::METHOD,
        Some(Route::post("/tiller/queue/order")),
        order,
    )?;
    registry.add(
        GetQueuePeople::METHOD,
        Some(Route::get("/tiller/queue/people")),
        people,
    )
}

fn told(app: &App) -> JobQueueStatus {
    job_queue::look_at(app, |queue| queue.status(app.host().now().unix))
}

async fn status(context: Context, _params: NoParams) -> Result<JobQueueStatus, ApiError> {
    Ok(told(&context.app))
}

async fn people(context: Context, _params: NoParams) -> Result<QueuePeople, ApiError> {
    let mut people = job_queue::look_at(&context.app, Queue::queued_by);

    people.retain(|_, user| !access::is_reserved(user));

    Ok(QueuePeople { people })
}

async fn post_job(context: Context, asked: QueueJobs) -> Result<JobQueueStatus, ApiError> {
    job_queue::enqueue(
        &context.app,
        asked.filenames,
        asked.reset,
        context.username(),
    )
    .await?;

    Ok(told(&context.app))
}

async fn delete_job(context: Context, asked: UnqueueJobs) -> Result<JobQueueStatus, ApiError> {
    let app = &context.app;
    let now = app.host().now().unix;

    if asked.all {
        job_queue::change_in_turn(app, |queue| queue.remove(|_| true, now)).await;
    } else {
        let unwanted = asked.job_ids.ok_or(ParamsError::Missing("job_ids"))?;
        let is_unwanted = |id: &str| unwanted.iter().any(|unwanted| unwanted == id);

        job_queue::change_in_turn(app, |queue| queue.remove(is_unwanted, now)).await;
    }

    Ok(told(app))
}

async fn pause(context: Context, _params: NoParams) -> Result<JobQueueStatus, ApiError> {
    job_queue::change(&context.app, Queue::pause);

    Ok(told(&context.app))
}

async fn start_when_asked(context: Context, _params: NoParams) -> Result<JobQueueStatus, ApiError> {
    start(&context.app).await;

    Ok(told(&context.app))
}

fn start(app: &App) -> impl Future<Output = ()> + use<> {
    let app = app.clone();
    let called_off = job_queue::look_at(&app, Queue::times_called_off);

    async move {
        job_queue::change_in_turn(&app, |queue| {
            queue.start(job_queue::what_the_printer_does(&app), called_off);
        })
        .await;
    }
}

async fn jump(context: Context, asked: JumpJobQueue) -> Result<JobQueueStatus, ApiError> {
    let app = &context.app;
    let now = app.host().now().unix;

    job_queue::change_in_turn(app, |queue| queue.jump(&asked.job_id, now)).await?;

    Ok(told(app))
}

async fn order(context: Context, asked: OrderJobQueue) -> Result<JobQueueStatus, ApiError> {
    let app = &context.app;
    let now = app.host().now().unix;

    job_queue::change_in_turn(app, |queue| queue.order(&asked.seen, &asked.wanted, now)).await?;

    Ok(told(app))
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = from_macros::run(app) => never,
        never = go_through(app) => never,
        never = job_queue::keep_saved(app) => never,
    }
}

async fn go_through(app: &App) -> Infallible {
    let mut events = app.firmware().events();
    let mut snapshots = app.firmware().watch();
    let mut observer = Observer::new(app);
    let mut loading: Option<Loading> = None;

    if observer.was_klipper_ready {
        observer.say_what_waits();
    }

    loop {
        while let Some(event) = events.next().now_or_never() {
            observer.hear(&event);
        }

        loading.take_if(Loading::is_over);
        snapshots.mark_unchanged();
        observer.look();

        let wanted = job_queue::look_at(app, Queue::load);

        if loading.as_ref().map(Loading::load) != wanted {
            loading = wanted.map(|load| Loading::begin(app, load));
        }

        tokio::select! {
            biased;

            event = events.next() => observer.hear(&event),
            () = app.job_queue().has_changed() => {}
            () = until_over(loading.as_mut()) => loading = None,
            _ = snapshots.changed() => {}
        }
    }
}

async fn until_over(loading: Option<&mut Loading>) {
    match loading {
        Some(loading) => loading.finish().await,
        None => pending().await,
    }
}

struct Observer<'a> {
    app: &'a App,
    recorder: Recorder,
    was_klipper_ready: bool,
}

impl<'a> Observer<'a> {
    fn new(app: &'a App) -> Self {
        Self {
            app,
            recorder: Recorder::that_keeps_nothing(),
            was_klipper_ready: is_klipper_ready(app),
        }
    }

    fn hear(&mut self, event: &Result<FirmwareEvent, FirmwareError>) {
        match event {
            Ok(FirmwareEvent::Output { .. }) => {}

            Ok(FirmwareEvent::State {
                state: KlippyState::Ready,
                ..
            }) => {
                self.was_klipper_ready = true;

                if has_printed_nothing_yet(&self.app.print().sight()) {
                    job_queue::change(self.app, Queue::klipper_started_afresh);
                }

                self.say_what_waits();
            }

            Ok(FirmwareEvent::State { state, .. }) => {
                self.lose_klipper(&Halt::KlipperLeft(*state));
                self.was_klipper_ready = false;
            }

            Err(_) => {
                self.lose_klipper(&Halt::KlipperNotHeard);
                self.was_klipper_ready = is_klipper_ready(self.app);

                if self.was_klipper_ready {
                    self.say_what_waits();
                }
            }
        }
    }

    fn say_what_waits(&self) {
        job_queue::change(self.app, Queue::say_what_a_restart_left_waiting);
    }

    fn lose_klipper(&self, why: &Halt) {
        let is_in_a_job = self.recorder.is_in_a_job();

        job_queue::change(self.app, |queue| {
            if self.was_klipper_ready || queue.state() != QueueState::Paused {
                queue.halt(why, is_in_a_job);
            }
        });
    }

    fn look(&mut self) {
        let sight = self.app.print().sight();
        let now = self.app.host().now().unix;

        while let Some(Entry { step, job, .. }) = self.recorder.look(&sight, now) {
            job_queue::change(self.app, |queue| match (step, job.end) {
                (Step::Begins, _) => queue.a_print_begins(&job.file),

                (Step::Ends, Some(end)) if end.how == Ending::Completed => {
                    queue.a_print_is_complete();
                }

                (Step::Ends, Some(end)) => {
                    let why = Halt::Ended {
                        file: job.file,
                        how: end.how,
                    };

                    queue.halt(&why, false);
                }

                (Step::Ends, None) | (Step::GoesOn, _) => {}
            });
        }
    }
}

fn is_klipper_ready(app: &App) -> bool {
    app.firmware()
        .read(|snapshot| snapshot.state == KlippyState::Ready)
}

fn has_printed_nothing_yet(sight: &Sight) -> bool {
    matches!(
        sight,
        Sight::NotPrinting { klipper: KlippyState::Ready, last: Some(last) }
            if last.stats.state == JobState::Standby
    )
}
