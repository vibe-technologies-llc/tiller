use redb::{ReadableDatabase as _, ReadableTable, Table, WriteTransaction};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::{
    Store, StoreError,
    measured::{Measured, MeasuredTotal, totals_after},
    schema::{JOB_DETAILS, JOB_TOTALS, JOBS, LAST_JOB, NEWEST_JOB_OF_FILE},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    Completed,
    Cancelled,
    Error,
    KlippyShutdown,
    KlippyDisconnect,
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct JobEnd {
    pub how: Ending,
    pub at: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Job {
    pub file: String,
    pub user: Option<String>,
    pub start: f64,
    pub start_by_klippers_clock: f64,
    pub total_duration: f64,
    pub print_duration: f64,
    pub filament_used: f64,
    pub end: Option<JobEnd>,
    #[serde(skip)]
    pub metadata: Map<String, Value>,
    #[serde(skip)]
    pub spools: Option<Vec<i64>>,
    #[serde(skip)]
    pub measured: Vec<Measured>,
}

impl Job {
    pub fn is_the_same_as(&self, other: &Self) -> bool {
        self.file == other.file && self.start.to_bits() == other.start.to_bits()
    }

    fn with(self, details: JobDetails) -> Self {
        Self {
            metadata: details.metadata,
            spools: details.spools,
            measured: details.measured,
            ..self
        }
    }
}

#[derive(Deserialize)]
struct OfAFile {
    file: String,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct JobDetails {
    metadata: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spools: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    measured: Vec<Measured>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct JobTotals {
    pub jobs: u64,
    pub total_duration: f64,
    pub print_duration: f64,
    pub filament_used: f64,
    pub longest_total_duration: f64,
    pub longest_print_duration: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Totals {
    #[serde(flatten)]
    pub jobs: JobTotals,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measured: Vec<MeasuredTotal>,
}

impl Totals {
    fn with(&self, job: &Job) -> Self {
        Self {
            jobs: self.jobs.with(job),
            measured: totals_after(&self.measured, &job.measured),
        }
    }
}

impl JobTotals {
    pub(crate) fn with(self, job: &Job) -> Self {
        Self {
            jobs: self.jobs + 1,
            total_duration: self.total_duration + job.total_duration,
            print_duration: self.print_duration + job.print_duration,
            filament_used: self.filament_used + job.filament_used,
            longest_total_duration: self.longest_total_duration.max(job.total_duration),
            longest_print_duration: self.longest_print_duration.max(job.print_duration),
        }
    }

    pub(crate) fn and(self, added: Self) -> Self {
        Self {
            jobs: self.jobs.saturating_add(added.jobs),
            total_duration: self.total_duration + added.total_duration,
            print_duration: self.print_duration + added.print_duration,
            filament_used: self.filament_used + added.filament_used,
            longest_total_duration: self
                .longest_total_duration
                .max(added.longest_total_duration),
            longest_print_duration: self
                .longest_print_duration
                .max(added.longest_print_duration),
        }
    }

    pub(crate) fn without(self, counted: Self) -> Self {
        let longest = |ours: f64, counted: f64| if ours > counted { ours } else { 0.0 };

        Self {
            jobs: self.jobs.saturating_sub(counted.jobs),
            total_duration: (self.total_duration - counted.total_duration).max(0.0),
            print_duration: (self.print_duration - counted.print_duration).max(0.0),
            filament_used: (self.filament_used - counted.filament_used).max(0.0),
            longest_total_duration: longest(
                self.longest_total_duration,
                counted.longest_total_duration,
            ),
            longest_print_duration: longest(
                self.longest_print_duration,
                counted.longest_print_duration,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobOrder {
    OldestFirst,
    NewestFirst,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobQuery {
    pub ended_before: Option<f64>,
    pub started_after: Option<f64>,
    pub order: JobOrder,
    pub skipped: usize,
    pub at_most: usize,
}

impl JobQuery {
    fn wants(&self, row: &[u8]) -> Result<bool, StoreError> {
        if self.ended_before.is_none() && self.started_after.is_none() {
            return Ok(true);
        }

        let job: Job = serde_json::from_slice(row)?;
        let ended = job.end.and_then(|end| end.at);

        Ok(self
            .ended_before
            .is_none_or(|before| ended.is_some_and(|ended| ended < before))
            && self.started_after.is_none_or(|after| job.start > after))
    }
}

pub(crate) type LastJobRow = (u64, Option<u64>);

impl Store {
    pub fn keep_job(&self, id: Option<u64>, job: &Job) -> Result<u64, StoreError> {
        let write = self.database.begin_write()?;
        let id = put(&write, id, job)?;

        write.commit()?;

        Ok(id)
    }

    pub fn job(&self, id: u64) -> Result<Option<Job>, StoreError> {
        let read = self.database.begin_read()?;

        job_in(&read.open_table(JOBS)?, &read.open_table(JOB_DETAILS)?, id)
    }

    pub fn newest_job_of(&self, file: &str) -> Result<Option<(u64, Job)>, StoreError> {
        let read = self.database.begin_read()?;

        newest_job_in(
            &read.open_table(NEWEST_JOB_OF_FILE)?,
            &read.open_table(JOBS)?,
            &read.open_table(JOB_DETAILS)?,
            file,
        )
    }

    pub fn job_in_progress(&self) -> Result<Option<(u64, Job)>, StoreError> {
        let read = self.database.begin_read()?;
        let last = read.open_table(LAST_JOB)?.get(())?.map(|row| row.value());

        let Some((_, Some(id))) = last else {
            return Ok(None);
        };

        let job = job_in(&read.open_table(JOBS)?, &read.open_table(JOB_DETAILS)?, id)?;

        Ok(job.map(|job| (id, job)))
    }

    pub fn jobs(&self, wanted: &JobQuery) -> Result<Vec<(u64, Job)>, StoreError> {
        let read = self.database.begin_read()?;
        let jobs = read.open_table(JOBS)?;
        let details = read.open_table(JOB_DETAILS)?;

        let mut rows = jobs.iter()?;
        let mut to_skip = wanted.skipped;
        let mut found = Vec::new();

        while found.len() < wanted.at_most {
            let row = match wanted.order {
                JobOrder::OldestFirst => rows.next(),
                JobOrder::NewestFirst => rows.next_back(),
            };
            let Some(row) = row else {
                break;
            };
            let (id, job) = row?;

            if !wanted.wants(job.value())? {
                continue;
            }

            if to_skip > 0 {
                to_skip -= 1;
                continue;
            }

            let id = id.value();
            let job: Job = serde_json::from_slice(job.value())?;

            found.push((id, job.with(details_in(&details, id)?)));
        }

        Ok(found)
    }

    pub fn delete_job(&self, id: u64) -> Result<bool, StoreError> {
        let write = self.database.begin_write()?;
        let deleted = row_in(&write.open_table(JOBS)?, id)?;

        write.open_table(JOBS)?.remove(id)?;
        write.open_table(JOB_DETAILS)?.remove(id)?;
        forget_in_progress(&write, |in_progress| in_progress == id)?;

        if let Some(deleted) = &deleted {
            find_another_newest_job_of(&write, &deleted.file, id)?;
        }

        write.commit()?;

        Ok(deleted.is_some())
    }

    pub fn delete_all_jobs(&self) -> Result<Vec<u64>, StoreError> {
        let write = self.database.begin_write()?;

        let ids = write
            .open_table(JOBS)?
            .iter()?
            .map(|row| Ok(row?.0.value()))
            .collect::<Result<Vec<_>, StoreError>>()?;

        write.open_table(JOBS)?.retain(|_, _| false)?;
        write.open_table(JOB_DETAILS)?.retain(|_, _| false)?;
        write.open_table(NEWEST_JOB_OF_FILE)?.retain(|_, _| false)?;
        forget_in_progress(&write, |_| true)?;
        write.commit()?;

        Ok(ids)
    }

    pub fn job_totals(&self) -> Result<JobTotals, StoreError> {
        Ok(self.totals()?.jobs)
    }

    pub fn totals(&self) -> Result<Totals, StoreError> {
        totals_in(&self.database.begin_read()?.open_table(JOB_TOTALS)?)
    }

    pub fn reset_totals(&self) -> Result<Totals, StoreError> {
        let write = self.database.begin_write()?;
        let last = totals_in(&write.open_table(JOB_TOTALS)?)?;

        write.open_table(JOB_TOTALS)?.remove(())?;
        write.commit()?;

        Ok(last)
    }
}

pub(crate) fn interrupt_what_is_in_progress(write: &WriteTransaction) -> Result<(), StoreError> {
    let last = write.open_table(LAST_JOB)?.get(())?.map(|row| row.value());

    let Some((_, Some(id))) = last else {
        return Ok(());
    };

    let left = job_in(
        &write.open_table(JOBS)?,
        &write.open_table(JOB_DETAILS)?,
        id,
    )?;

    if let Some(job) = left {
        let interrupted = Job {
            end: Some(JobEnd {
                how: Ending::Interrupted,
                at: None,
            }),
            ..job
        };

        put(write, Some(id), &interrupted)?;
    }

    Ok(())
}

fn put(write: &WriteTransaction, id: Option<u64>, job: &Job) -> Result<u64, StoreError> {
    let (newest, in_progress) = write
        .open_table(LAST_JOB)?
        .get(())?
        .map_or((0, None), |row| row.value());

    let is_the_newest =
        row_in(&write.open_table(JOBS)?, newest)?.is_some_and(|row| row.is_the_same_as(job));
    let id = id.or(is_the_newest.then_some(newest));

    let before = match id {
        Some(id) => row_in(&write.open_table(JOBS)?, id)?,
        None => None,
    };
    let is_someone_elses = before.as_ref().is_some_and(|row| !row.is_the_same_as(job));
    let id = id
        .filter(|_| !is_someone_elses)
        .unwrap_or_else(|| newest.saturating_add(1));

    if in_progress.is_some_and(|left| left != id) {
        interrupt_what_is_in_progress(write)?;
    }

    let has_ended_now =
        job.end.is_some() && (is_someone_elses || before.is_none_or(|before| before.end.is_none()));

    if has_ended_now {
        let mut totals = write.open_table(JOB_TOTALS)?;

        let last: Totals = totals_in(&totals)?;
        let now = serde_json::to_vec(&last.with(job))?;

        totals.insert((), now.as_slice())?;
    }

    write_rows(write, id, job)?;
    write
        .open_table(LAST_JOB)?
        .insert((), (newest.max(id), job.end.is_none().then_some(id)))?;

    Ok(id)
}

pub(crate) fn write_rows(write: &WriteTransaction, id: u64, job: &Job) -> Result<(), StoreError> {
    let row = serde_json::to_vec(job)?;
    let details = serde_json::to_vec(&JobDetails {
        metadata: job.metadata.clone(),
        spools: job.spools.clone(),
        measured: match job.end {
            Some(_) => job
                .measured
                .iter()
                .map(Measured::without_its_tally)
                .collect(),
            None => job.measured.clone(),
        },
    })?;

    write.open_table(JOBS)?.insert(id, row.as_slice())?;
    write
        .open_table(JOB_DETAILS)?
        .insert(id, details.as_slice())?;
    note_the_newest(&mut write.open_table(NEWEST_JOB_OF_FILE)?, &job.file, id)
}

fn note_the_newest(
    newest: &mut Table<'_, &'static str, u64>,
    file: &str,
    id: u64,
) -> Result<(), StoreError> {
    let is_newer = newest.get(file)?.is_none_or(|known| known.value() < id);

    if is_newer {
        newest.insert(file, id)?;
    }

    Ok(())
}

pub(crate) fn find_the_newest_job_of_every_file(
    write: &WriteTransaction,
) -> Result<(), StoreError> {
    let mut newest = write.open_table(NEWEST_JOB_OF_FILE)?;

    newest.retain(|_, _| false)?;

    for row in write.open_table(JOBS)?.iter()? {
        let (id, job) = row?;
        let OfAFile { file } = serde_json::from_slice(job.value())?;

        note_the_newest(&mut newest, &file, id.value())?;
    }

    Ok(())
}

fn find_another_newest_job_of(
    write: &WriteTransaction,
    file: &str,
    deleted: u64,
) -> Result<(), StoreError> {
    let mut newest = write.open_table(NEWEST_JOB_OF_FILE)?;

    if newest.get(file)?.map(|known| known.value()) != Some(deleted) {
        return Ok(());
    }

    newest.remove(file)?;

    for row in write.open_table(JOBS)?.range(..deleted)?.rev() {
        let (id, job) = row?;
        let job: OfAFile = serde_json::from_slice(job.value())?;

        if job.file == file {
            newest.insert(file, id.value())?;
            break;
        }
    }

    Ok(())
}

fn forget_in_progress(
    write: &WriteTransaction,
    is_gone: impl FnOnce(u64) -> bool,
) -> Result<(), StoreError> {
    let mut last = write.open_table(LAST_JOB)?;

    let row = last.get(())?.map(|row| row.value());

    if let Some((newest, Some(id))) = row
        && is_gone(id)
    {
        last.insert((), (newest, None))?;
    }

    Ok(())
}

fn row_in(
    jobs: &impl ReadableTable<u64, &'static [u8]>,
    id: u64,
) -> Result<Option<Job>, StoreError> {
    jobs.get(id)?
        .map(|row| serde_json::from_slice(row.value()).map_err(StoreError::from))
        .transpose()
}

fn job_in(
    jobs: &impl ReadableTable<u64, &'static [u8]>,
    details: &impl ReadableTable<u64, &'static [u8]>,
    id: u64,
) -> Result<Option<Job>, StoreError> {
    let Some(job) = row_in(jobs, id)? else {
        return Ok(None);
    };

    Ok(Some(job.with(details_in(details, id)?)))
}

pub(crate) fn newest_job_in(
    newest: &impl ReadableTable<&'static str, u64>,
    jobs: &impl ReadableTable<u64, &'static [u8]>,
    details: &impl ReadableTable<u64, &'static [u8]>,
    file: &str,
) -> Result<Option<(u64, Job)>, StoreError> {
    let Some(id) = newest.get(file)?.map(|known| known.value()) else {
        return Ok(None);
    };

    Ok(job_in(jobs, details, id)?.map(|job| (id, job)))
}

fn details_in(
    details: &impl ReadableTable<u64, &'static [u8]>,
    id: u64,
) -> Result<JobDetails, StoreError> {
    let details = details
        .get(id)?
        .map(|row| serde_json::from_slice::<JobDetails>(row.value()))
        .transpose()?;

    Ok(details.unwrap_or_default())
}

pub(crate) fn totals_in<T: DeserializeOwned + Default>(
    totals: &impl ReadableTable<(), &'static [u8]>,
) -> Result<T, StoreError> {
    let totals = totals
        .get(())?
        .map(|row| serde_json::from_slice(row.value()))
        .transpose()?;

    Ok(totals.unwrap_or_default())
}
