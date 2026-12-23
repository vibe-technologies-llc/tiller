use std::convert::Infallible;

use tiller_files::{FileVersion, RelativePath};
use tiller_store::{QueuedJob, Store, StoreError};
use tokio::time::sleep;

use super::{JobQueue, queue::Job};
use crate::{ApiError, App};

impl JobQueue {
    fn is_on_disk(&self) -> bool {
        let jobs = self.queue.lock().jobs_to_keep();

        self.on_disk.lock().as_ref() == Some(&jobs)
    }

    fn write_to(&self, store: &Store) -> Result<(), StoreError> {
        if self.is_on_disk() {
            return Ok(());
        }

        *self.on_disk.lock() = None;

        let jobs = self.queue.lock().jobs_to_keep();
        let rows = jobs.iter().map(row_of).collect::<Vec<_>>();

        store.keep_job_queue(&rows)?;
        *self.on_disk.lock() = Some(jobs);

        Ok(())
    }
}

pub fn jobs_kept_in(store: &Store) -> Result<Vec<Job>, StoreError> {
    Ok(store.job_queue()?.into_iter().filter_map(job_in).collect())
}

pub async fn save(app: &App) -> Result<(), ApiError> {
    if app.job_queue().is_on_disk() {
        return Ok(());
    }

    let in_its_turn = app.clone();

    app.store()
        .write(move |store| Ok(in_its_turn.job_queue().write_to(store)?))
        .await
        .inspect_err(|error| tracing::warn!(%error, "the job queue was not saved"))
}

pub async fn keep_saved(app: &App) -> Infallible {
    loop {
        while save(app).await.is_err() {
            sleep(app.limits().save_again_after).await;
        }

        app.job_queue().is_to_be_saved.notified().await;
    }
}

fn row_of(job: &Job) -> QueuedJob {
    QueuedJob {
        id: job.id.clone(),
        file: job.file.to_string(),
        size: job.version.size,
        modified: job.version.modified,
        user: job.user.clone(),
        added: job.added,
    }
}

fn job_in(row: QueuedJob) -> Option<Job> {
    let file = RelativePath::parse(&row.file)
        .inspect_err(|error| tracing::warn!(%error, "a queued job of before is left out"))
        .ok()?;

    Some(Job {
        id: row.id,
        file,
        version: FileVersion {
            size: row.size,
            modified: row.modified,
        },
        user: row.user,
        added: row.added,
    })
}
