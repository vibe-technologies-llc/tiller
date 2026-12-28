mod owed;

use std::{convert::Infallible, future::pending};

use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_files::{Files, RelativePath};
use tiller_protocol::{
    Call, Notification,
    calls::history::{
        AllTotals, AuxiliaryField, DeleteJob, DeletedJobs, FoundJob, GetJob, GetJobTotals,
        HistoryAction, HistoryChange, HistoryImported, HistoryJob, ImportHistory, JobList,
        JobStatus, JobTotals, LastTotals, ListJobs, ResetJobTotals,
    },
};
use tiller_store::{Ending, Job, JobOrder, JobQuery, Measured, Store, StoreError};
use tokio::{sync::watch::Receiver, time::Instant};

use self::owed::Owed;
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    files::Pace,
    gcodes::record::{LastJob, Record, uid_of},
    import,
    params::ParamsError,
    print::recorder::{Entry, Recorder, Step},
    spoolman::Spoolman,
    until::until,
};

const LISTED_BY_DEFAULT: i64 = 50;
const NOT_LIMITED_IN_TIME: f64 = -1.0;
const FILE_VERSION: [&str; 2] = ["size", "modified"];
const TOLD_ELSEWHERE_IN_A_JOB: [&str; 3] = ["filename", "job_id", "print_start_time"];

#[derive(Deserialize)]
struct Listing {
    limit: Option<i64>,
    #[serde(default)]
    start: i64,
    since: Option<f64>,
    before: Option<f64>,
    order: Option<String>,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListJobs::METHOD,
        Some(Route::get("/server/history/list")),
        list,
    )?;
    registry.add(
        GetJobTotals::METHOD,
        Some(Route::get("/server/history/totals")),
        totals,
    )?;
    registry.add(
        ResetJobTotals::METHOD,
        Some(Route::post("/server/history/reset_totals")),
        reset_totals,
    )?;
    registry.add(
        GetJob::METHOD,
        Some(Route::get("/server/history/job")),
        get_job,
    )?;
    registry.add(
        DeleteJob::METHOD,
        Some(Route::delete("/server/history/job")),
        delete_job,
    )?;
    registry.add(
        ImportHistory::METHOD,
        Some(Route::post("/tiller/history/import")),
        import_prints,
    )
}

async fn list(context: Context, asked: Listing) -> Result<JobList, ApiError> {
    let wanted = query_of(asked)?;

    let found = context
        .app
        .store()
        .read(move |store| Ok(store.jobs(&wanted)?))
        .await?;
    let jobs = described(&context.app, found).await?;

    Ok(JobList {
        count: jobs.len(),
        jobs,
    })
}

fn query_of(asked: Listing) -> Result<JobQuery, ApiError> {
    let order = asked
        .order
        .map_or_else(|| "DESC".to_owned(), |order| order.to_uppercase());
    let limit = asked.limit.unwrap_or(LISTED_BY_DEFAULT);
    let moment = |given: Option<f64>| given.filter(|moment| !is_unlimited(*moment));

    let everything = JobQuery {
        ended_before: moment(asked.before),
        started_after: moment(asked.since),
        order: match order.as_str() {
            "ASC" => JobOrder::OldestFirst,
            "DESC" => JobOrder::NewestFirst,
            _ => return Err(ApiError::InvalidOrder(order)),
        },
        skipped: 0,
        at_most: usize::MAX,
    };

    if limit <= 0 {
        return Ok(everything);
    }

    Ok(JobQuery {
        skipped: usize::try_from(asked.start).unwrap_or(0),
        at_most: usize::try_from(limit).unwrap_or(usize::MAX),
        ..everything
    })
}

fn is_unlimited(moment: f64) -> bool {
    moment.to_bits() == NOT_LIMITED_IN_TIME.to_bits()
}

async fn totals(context: Context, _asked: GetJobTotals) -> Result<AllTotals, ApiError> {
    let totals = context
        .app
        .store()
        .read(|store| Ok(store.totals()?))
        .await?;

    Ok(AllTotals {
        job_totals: told(totals.jobs),
        auxiliary_totals: context.app.sensors().told_totals(&totals.measured),
    })
}

async fn reset_totals(context: Context, _asked: ResetJobTotals) -> Result<LastTotals, ApiError> {
    let app = context.app.clone();

    let last = context
        .app
        .store()
        .write(move |store| {
            if app.print().current().is_some() {
                return Err(ApiError::TotalsDuringAJob);
            }

            Ok(store.reset_totals()?)
        })
        .await?;

    Ok(LastTotals {
        last_totals: told(last.jobs),
        last_auxiliary_totals: context.app.sensors().told_totals(&last.measured),
    })
}

async fn get_job(context: Context, GetJob { uid }: GetJob) -> Result<FoundJob, ApiError> {
    let id = id_in(&uid)?;

    let found = context
        .app
        .store()
        .read(move |store| Ok(store.job(id)?))
        .await?;
    let job = found.map(|job| (id, job));

    described(&context.app, job.into_iter().collect())
        .await?
        .pop()
        .map(|job| FoundJob { job })
        .ok_or(ApiError::JobMissing(uid))
}

async fn delete_job(context: Context, asked: DeleteJob) -> Result<DeletedJobs, ApiError> {
    let store = context.app.store();

    if asked.all {
        let deleted = store.write(|store| Ok(store.delete_all_jobs()?)).await?;

        return Ok(DeletedJobs {
            deleted_jobs: deleted.into_iter().map(uid_of).collect(),
        });
    }

    let uid = asked.uid.ok_or(ParamsError::Missing("uid"))?;
    let id = id_in(&uid)?;

    if !store.write(move |store| Ok(store.delete_job(id)?)).await? {
        return Err(ApiError::JobMissing(uid));
    }

    Ok(DeletedJobs {
        deleted_jobs: vec![uid],
    })
}

async fn import_prints(
    context: Context,
    asked: ImportHistory,
) -> Result<HistoryImported, ApiError> {
    context.app.print().refuse_if_on().await?;

    let theirs = import::read_prints(&asked.from, asked.api_key, context.app.host().way_out())
        .await
        .map_err(|error| ApiError::PrintsNotImported(Box::new(error)))?;
    let history = theirs.history;

    let came = context
        .app
        .store()
        .write_if(context.app.print().refuse_if_on(), move |store| {
            Ok(import::keep_prints(store, history)?)
        })
        .await?;

    tracing::info!(prints = came.new, "imported prints of a Moonraker");

    if came.new > 0 {
        context.app.gcodes().look_over();
        context.app.connections().have_everybody_connect_again(
            context.connection.map(|connection| connection.id()),
            context.answered,
        );
    }

    Ok(HistoryImported {
        moonraker: theirs.moonraker,
        new: came.new,
        already_there: came.already_there,
        recorded_by_both: came.recorded_by_both,
        not_here_any_more: came.not_here_any_more,
        not_over_yet: came.not_over_yet,
        left_out: theirs.left_out,
    })
}

pub async fn run(app: &App) -> Infallible {
    let mut recorder = Recorder::new(left_in_progress(app).await, app.limits().keep_job_every)
        .that_measures(app.sensors().tracked_fields());
    let mut owed = Owed::default();
    let mut snapshots = app.firmware().watch();
    let mut let_go = app.print().watch_what_is_let_go();
    let mut spools = app.spoolman().map(Spoolman::watch_active);

    loop {
        snapshots.mark_unchanged();
        let_go.mark_unchanged();

        if let Some(spools) = &mut spools {
            recorder.is_fed_from(*spools.borrow_and_update());
        }

        for measurement in app.sensors().take_what_was_heard() {
            recorder.hears(&measurement);
        }

        let sight = app.print().sight();
        let now = app.host().now().unix;

        while let Some(mut entry) = recorder.look(&sight, now) {
            if entry.step == Step::Begins {
                entry.job.user = app.print().take_starter_of(&entry.job.file);
                recorder.is_started_by(entry.job.user.clone());
            }

            owed.add(entry);
            write_what_is_owed(app, &mut recorder, &mut owed).await;
        }

        write_what_is_owed(app, &mut recorder, &mut owed).await;

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = let_go.changed() => {}
            () = another_spool(&mut spools) => {}
            () = app.sensors().hear_more() => {}
            () = until(owed.due_at()) => {}
        }
    }
}

async fn another_spool(spools: &mut Option<Receiver<Option<i64>>>) {
    if let Some(spools) = spools
        && spools.changed().await.is_ok()
    {
        return;
    }

    pending::<()>().await;
}

async fn write_what_is_owed(app: &App, recorder: &mut Recorder, owed: &mut Owed) {
    while let Some(entry) = owed.next(Instant::now()) {
        match write_down(app, recorder, entry.clone()).await {
            Err(error) if error.is_a_fault_of_the_store() => {
                owed.put_back(entry, Instant::now() + app.limits().save_again_after);
            }

            _written_or_never_to_be => {}
        }
    }
}

async fn left_in_progress(app: &App) -> Option<(u64, Job)> {
    app.store()
        .read(|store| Ok(store.job_in_progress()?))
        .await
        .inspect_err(|error| tracing::warn!(%error, "the job in progress was not read"))
        .ok()
        .flatten()
}

async fn write_down(
    app: &App,
    recorder: &mut Recorder,
    Entry { step, id, job }: Entry,
) -> Result<(), ApiError> {
    let files = app.files().all().clone();
    let written = app
        .store()
        .write(move |store| {
            if step == Step::GoesOn && is_deleted(store, id)? {
                return Ok(None);
            }

            let (id, job) = keep(store, &files, id, job)?;

            let told = describe(&files, id, &job);

            Ok(Some((id, job, told)))
        })
        .await
        .inspect_err(|error| tracing::warn!(%error, "the history was not written"))?;

    let Some((id, job, told)) = written else {
        return Ok(());
    };

    if step != Step::Ends {
        recorder.is_kept(id, job);
    }

    let action = match step {
        Step::Begins => HistoryAction::Added,
        Step::Ends => HistoryAction::Finished,
        Step::GoesOn => return Ok(()),
    };

    tracing::info!(
        job = told.job_id,
        file = told.filename,
        status = ?told.status,
        "the history changed"
    );
    app.notify(&Notification::HistoryChanged {
        change: HistoryChange { action, job: told },
    });

    Ok(())
}

struct Printed {
    record: Record,
    metadata: Map<String, Value>,
}

fn is_deleted(store: &Store, id: Option<u64>) -> Result<bool, StoreError> {
    match id {
        Some(id) => Ok(store.job(id)?.is_none()),
        None => Ok(false),
    }
}

fn keep(
    store: &Store,
    files: &Files,
    id: Option<u64>,
    mut job: Job,
) -> Result<(u64, Job), StoreError> {
    let printed = printed_file(store, files, &job)
        .inspect_err(|error| tracing::warn!(%error, "the metadata of a job was not read"))
        .ok()
        .flatten();

    if let Some(printed) = &printed
        && job.metadata.is_empty()
    {
        job.metadata.clone_from(&printed.metadata);
    }

    let id = store.keep_job(id, &job)?;

    if let Some(Printed { record, metadata }) = printed
        && FILE_VERSION
            .iter()
            .all(|key| metadata.get(*key) == job.metadata.get(*key))
    {
        let last = LastJob {
            id: uid_of(id),
            start: job.start,
        };

        if let Err(error) = record.note_last_job(store, &last) {
            tracing::warn!(%error, "a file's last job was not kept");
        }
    }

    Ok((id, job))
}

fn printed_file(store: &Store, files: &Files, job: &Job) -> Result<Option<Printed>, ApiError> {
    let Some(record) = Record::find(store, files, &RelativePath::parse(&job.file)?)? else {
        return Ok(None);
    };
    let metadata = metadata_for_a_job(&record)?;

    Ok(Some(Printed { record, metadata }))
}

fn metadata_for_a_job(record: &Record) -> Result<Map<String, Value>, ApiError> {
    let metadata = serde_json::to_value(record.metadata()?).map_err(StoreError::from)?;

    let Value::Object(mut metadata) = metadata else {
        return Ok(Map::new());
    };

    metadata.retain(|key, _| !TOLD_ELSEWHERE_IN_A_JOB.contains(&key.as_str()));

    Ok(metadata)
}

async fn described(app: &App, jobs: Vec<(u64, Job)>) -> Result<Vec<HistoryJob>, ApiError> {
    app.files()
        .run(Pace::Quick, move |files| {
            Ok(jobs
                .iter()
                .map(|(id, job)| describe(files, *id, job))
                .collect())
        })
        .await
}

fn describe(files: &Files, id: u64, job: &Job) -> HistoryJob {
    HistoryJob {
        job_id: uid_of(id),
        user: job.user.clone(),
        filename: job.file.clone(),
        exists: is_still_there(files, job),
        status: job
            .end
            .map_or(JobStatus::InProgress, |end| status_of(end.how)),
        start_time: job.start,
        end_time: job.end.and_then(|end| end.at),
        print_duration: job.print_duration,
        total_duration: job.total_duration,
        filament_used: job.filament_used,
        metadata: job.metadata.clone(),
        auxiliary_data: job
            .spools
            .as_deref()
            .map(told_of_spools)
            .into_iter()
            .chain(job.measured.iter().map(told_of_a_sensor))
            .collect(),
    }
}

fn told_of_spools(spools: &[i64]) -> AuxiliaryField {
    AuxiliaryField {
        provider: "spoolman".to_owned(),
        name: "spool_ids".to_owned(),
        value: spools.into(),
        description: "Spool IDs used".to_owned(),
        units: None,
    }
}

fn told_of_a_sensor(measured: &Measured) -> AuxiliaryField {
    AuxiliaryField {
        provider: measured.provider.clone(),
        name: measured.name.clone(),
        value: measured.value.clone(),
        description: measured.description.clone(),
        units: measured.units.clone(),
    }
}

fn is_still_there(files: &Files, job: &Job) -> bool {
    let version = RelativePath::parse(&job.file)
        .ok()
        .and_then(|path| files.gcode_version(&path).ok().flatten());

    let then = job.metadata.get("modified").and_then(Value::as_f64);

    version.is_some_and(|now| then.is_none_or(|then| then.to_bits() == now.modified.to_bits()))
}

fn status_of(ending: Ending) -> JobStatus {
    match ending {
        Ending::Completed => JobStatus::Completed,
        Ending::Cancelled => JobStatus::Cancelled,
        Ending::Error => JobStatus::Error,
        Ending::KlippyShutdown => JobStatus::KlippyShutdown,
        Ending::KlippyDisconnect => JobStatus::KlippyDisconnect,
        Ending::Interrupted => JobStatus::Interrupted,
    }
}

fn told(totals: tiller_store::JobTotals) -> JobTotals {
    JobTotals {
        total_jobs: totals.jobs,
        total_time: totals.total_duration,
        total_print_time: totals.print_duration,
        total_filament_used: totals.filament_used,
        longest_job: totals.longest_total_duration,
        longest_print: totals.longest_print_duration,
    }
}

fn id_in(uid: &str) -> Result<u64, ApiError> {
    u64::from_str_radix(uid, 16).map_err(|_| ApiError::JobMissing(uid.to_owned()))
}
