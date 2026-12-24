use std::pin::Pin;

use futures_util::FutureExt as _;
use tiller_firmware::FirmwareError;
use tiller_protocol::{
    KlippyState,
    objects::{PAUSE_RESUME, PauseResume},
};
use tokio::time::sleep;

use crate::{
    ApiError, App,
    job_queue::{self, Cause, Halt, Load},
    klipper,
    print::{PrintStage, ToPrint, start_file},
};

pub struct Loading {
    load: Load,
    work: Pin<Box<dyn Future<Output = ()> + Send>>,
}

impl Loading {
    pub fn begin(app: &App, load: Load) -> Self {
        Self {
            load,
            work: Box::pin(start_the_next_job(app.clone(), load)),
        }
    }

    pub fn load(&self) -> Load {
        self.load
    }

    pub fn is_over(&mut self) -> bool {
        self.work.as_mut().now_or_never().is_some()
    }

    pub async fn finish(&mut self) {
        self.work.as_mut().await;
    }
}

async fn start_the_next_job(app: App, load: Load) {
    let section = &app.config().job_queue;

    match load.cause {
        Cause::Person => {}
        Cause::Startup => sleep(app.limits().load_after_startup).await,
        Cause::Completion => sleep(section.job_transition_delay.get()).await,
    }

    let transition = section.job_transition_gcode.trim();

    if load.cause == Cause::Completion && !transition.is_empty() {
        if job_queue::look_at(&app, |queue| queue.due_in(load)).is_none() {
            return;
        }

        if let Err(error) = klipper::run(&app, transition).await {
            let why = Halt::TransitionFailed(error);

            job_queue::change(&app, |queue| queue.is_not_started(load, &why));
            return;
        }
    }

    while let Some(job) = job_queue::change(&app, |queue| queue.give_away_next(load)) {
        if let Err(error) = job_queue::save(&app).await {
            let why = Halt::NotSaved {
                file: job.file.to_string(),
                error,
            };

            job_queue::change(&app, |queue| queue.is_not_started(load, &why));
            return;
        }

        let wanted = ToPrint {
            file: job.file.clone(),
            only_as: Some(job.version),
            user: job.user,
        };

        let answer = start_file(&app, wanted, || {
            refuse_unless_the_printer_is_free(&app, load.cause)?;

            if job_queue::change(&app, |queue| queue.may_start(load, &job.id)) {
                Ok(())
            } else {
                Err(ApiError::StartCalledOff)
            }
        })
        .await;

        match answer {
            Err(ApiError::StartCalledOff) => {}

            Ok(_) | Err(ApiError::Firmware(FirmwareError::HungUp)) => {
                let now = app.host().now().unix;

                job_queue::change(&app, |queue| queue.is_started(load, &job.id, now));
                return;
            }

            Err(error) => {
                let why = Halt::NotStarted {
                    file: job.file.to_string(),
                    error,
                };

                job_queue::change(&app, |queue| queue.is_not_started(load, &why));
                return;
            }
        }
    }
}

fn refuse_unless_the_printer_is_free(app: &App, cause: Cause) -> Result<(), ApiError> {
    if let Some(print) = app.print().current()
        && print.stage != PrintStage::Starting
    {
        return Err(ApiError::PrintIsOn(print));
    }

    let (state, is_paused) = app.firmware().read(|snapshot| {
        let pauses = snapshot.status.read::<PauseResume>(PAUSE_RESUME);

        (
            snapshot.state,
            pauses.is_some_and(|pauses| pauses.is_paused),
        )
    });

    if state != KlippyState::Ready {
        return Err(ApiError::KlipperNotReady);
    }

    if is_paused && cause != Cause::Person {
        return Err(ApiError::PrinterIsPaused);
    }

    Ok(())
}
