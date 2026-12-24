use std::collections::{BTreeMap, HashMap, HashSet};

use redb::{ReadableTable as _, Table, WriteTransaction};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::{
    GcodeFile, Job, JobTotals, KeyPath, Namespace, Store, StoreError, Totals, gcode_file,
    job::{find_the_newest_job_of_every_file, newest_job_in, totals_in, write_rows},
    nested,
    schema::{
        GCODE_FILES, IMPORTED_ITEMS, IMPORTED_JOBS, IMPORTED_TOTALS, ITEMS, JOB_DETAILS,
        JOB_TOTALS, JOBS, LAST_JOB, NEWEST_JOB_OF_FILE,
    },
    store::record_in,
};

const STARTS_OF_ONE_PRINT_APART: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhenDifferent {
    KeepOurs,
    TakeTheirs,
}

#[derive(Clone, Debug)]
pub struct BroughtItem {
    pub namespace: Namespace,
    pub key: KeyPath,
    pub value: Value,
}

#[derive(Clone, Debug, Default)]
pub struct HistoryBrought {
    pub jobs: Vec<Job>,
    pub totals: JobTotals,
}

#[derive(Clone, Debug)]
pub struct Brought {
    pub items: Vec<BroughtItem>,
    pub history: Option<HistoryBrought>,
    pub when_different: WhenDifferent,
}

#[derive(Debug)]
pub enum Fate {
    New,
    AlreadyThere,
    Updated,
    ReplacedOurs,
    KeptOurs,
    DeletedHere,
    Refused(StoreError),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportedHistory {
    pub new: usize,
    pub already_there: usize,
    pub recorded_by_both: usize,
    pub not_here_any_more: usize,
    pub not_over_yet: usize,
}

#[derive(Debug)]
pub struct WhatCame {
    pub items: Vec<Fate>,
    pub history: ImportedHistory,
}

pub type NewNumbers = BTreeMap<u64, u64>;

#[derive(Debug)]
pub struct RecordBesideTheHistory<'a> {
    pub file: GcodeFile,
    pub new_numbers: &'a NewNumbers,
    pub newest_job_if_brought: Option<(u64, Job)>,
}

impl Store {
    pub fn import(
        &self,
        brought: &Brought,
        changed_record: impl Fn(&RecordBesideTheHistory<'_>) -> Option<Vec<u8>>,
    ) -> Result<WhatCame, StoreError> {
        let write = self.database.begin_write()?;

        let items = brought
            .items
            .iter()
            .map(|item| self.import_item(&write, item, brought.when_different))
            .collect::<Result<Vec<_>, _>>()?;

        let history = match &brought.history {
            Some(history) => {
                import_history(&write, history, brought.when_different, changed_record)?
            }

            None => ImportedHistory::default(),
        };

        write.commit()?;

        Ok(WhatCame { items, history })
    }

    fn import_item(
        &self,
        write: &WriteTransaction,
        BroughtItem {
            namespace,
            key,
            value: theirs,
        }: &BroughtItem,
        when_different: WhenDifferent,
    ) -> Result<Fate, StoreError> {
        let name = serde_json::to_string(&(key.record(), key.below()))?;
        let last_brought = write
            .open_table(IMPORTED_ITEMS)?
            .get((namespace.as_str(), name.as_str()))?
            .map(|kept| kept.value().to_owned());
        let ours = record_in(&write.open_table(ITEMS)?, namespace, key)?
            .and_then(|record| nested::find(record, key.below()));

        let fate = match (&ours, &last_brought) {
            (Some(ours), _) if ours == theirs => Fate::AlreadyThere,
            (Some(ours), Some(last)) if *last == fingerprint_of(ours) => Fate::Updated,
            (None, None) => Fate::New,
            _ if when_different == WhenDifferent::TakeTheirs => Fate::ReplacedOurs,
            (Some(_), _) => Fate::KeptOurs,
            (None, Some(_)) => Fate::DeletedHere,
        };

        if matches!(fate, Fate::KeptOurs | Fate::DeletedHere) {
            return Ok(fate);
        }

        if !matches!(fate, Fate::AlreadyThere) {
            match self.insert_in(write, namespace, key, theirs) {
                Err(error) if error.is_about_what_was_given() => return Ok(Fate::Refused(error)),
                done => done?,
            }
        }

        write.open_table(IMPORTED_ITEMS)?.insert(
            (namespace.as_str(), name.as_str()),
            fingerprint_of(theirs).as_slice(),
        )?;

        Ok(fate)
    }
}

fn fingerprint_of(value: &Value) -> Vec<u8> {
    let mut sorted = value.clone();

    sorted.sort_all_objects();
    Sha256::digest(sorted.to_string()).to_vec()
}

fn import_history(
    write: &WriteTransaction,
    HistoryBrought { jobs, totals }: &HistoryBrought,
    when_different: WhenDifferent,
    changed_record: impl Fn(&RecordBesideTheHistory<'_>) -> Option<Vec<u8>>,
) -> Result<ImportedHistory, StoreError> {
    let ours = our_jobs(write)?;

    let Sorted {
        new,
        recorded_by_both,
        told,
    } = sort_out(write, &ours, jobs, when_different)?;

    if !new.is_empty() {
        let numbers = put_in_between(write, &ours, &new)?;

        find_the_newest_job_of_every_file(write)?;
        change_records(write, &numbers, &new, changed_record)?;
    }

    add_totals(write, *totals, recorded_by_both)?;

    Ok(told)
}

struct Sorted<'a> {
    new: Vec<&'a Job>,
    recorded_by_both: JobTotals,
    told: ImportedHistory,
}

fn sort_out<'a>(
    write: &WriteTransaction,
    ours: &[(u64, Job)],
    theirs: &'a [Job],
    when_different: WhenDifferent,
) -> Result<Sorted<'a>, StoreError> {
    let mut imported = write.open_table(IMPORTED_JOBS)?;

    let mut ours_by_file = HashMap::<&str, Vec<(&Job, bool)>>::new();
    let mut sorted = Sorted {
        new: Vec::new(),
        recorded_by_both: JobTotals::default(),
        told: ImportedHistory::default(),
    };

    for (_, job) in ours {
        let was_brought = imported
            .get((job.file.as_str(), job.start.to_bits()))?
            .is_some();

        ours_by_file
            .entry(&job.file)
            .or_default()
            .push((job, was_brought));
    }

    for job in theirs {
        if job.end.is_none() {
            sorted.told.not_over_yet += 1;
            continue;
        }

        let of_this_file = ours_by_file
            .get(job.file.as_str())
            .map_or(&[][..], Vec::as_slice);
        let was_brought_before = imported
            .insert((job.file.as_str(), job.start.to_bits()), ())?
            .is_some();

        if was_brought_before {
            if of_this_file
                .iter()
                .any(|(ours, _)| ours.is_the_same_as(job))
            {
                sorted.told.already_there += 1;
            } else if when_different == WhenDifferent::TakeTheirs {
                sorted.told.new += 1;
                sorted.new.push(job);
            } else {
                sorted.told.not_here_any_more += 1;
            }
        } else if of_this_file
            .iter()
            .any(|&(ours, was_brought)| !was_brought && are_one_print(ours, job))
        {
            sorted.told.recorded_by_both += 1;
            sorted.recorded_by_both = sorted.recorded_by_both.with(job);
        } else {
            sorted.told.new += 1;
            sorted.new.push(job);
        }
    }

    Ok(sorted)
}

fn are_one_print(ours: &Job, theirs: &Job) -> bool {
    let began_together = (ours.start - theirs.start).abs() <= STARTS_OF_ONE_PRINT_APART;
    let ran_at_one_time = ours.start < theirs.start + theirs.total_duration
        && theirs.start < ours.start + ours.total_duration;

    began_together || ran_at_one_time
}

fn our_jobs(write: &WriteTransaction) -> Result<Vec<(u64, Job)>, StoreError> {
    write
        .open_table(JOBS)?
        .iter()?
        .map(|row| {
            let (id, job) = row?;

            Ok((id.value(), serde_json::from_slice(job.value())?))
        })
        .collect()
}

fn put_in_between(
    write: &WriteTransaction,
    ours: &[(u64, Job)],
    new: &[&Job],
) -> Result<NewNumbers, StoreError> {
    let (mut newest, in_progress) = write
        .open_table(LAST_JOB)?
        .get(())?
        .map_or((0, None), |row| row.value());

    let mut new = new.iter().peekable();
    let mut has_begun = false;
    let mut numbers = NewNumbers::new();

    for (id, job) in ours {
        while let Some(older) = new.next_if(|theirs| theirs.start < job.start) {
            newest += 1;
            has_begun = true;
            write_rows(write, newest, older)?;
        }

        if has_begun {
            newest += 1;
            numbers.insert(*id, newest);
            move_row(&mut write.open_table(JOBS)?, *id, newest)?;
            move_row(&mut write.open_table(JOB_DETAILS)?, *id, newest)?;
        }
    }

    for later in new {
        newest += 1;
        write_rows(write, newest, later)?;
    }

    let in_progress = in_progress.map(|id| numbers.get(&id).copied().unwrap_or(id));

    write
        .open_table(LAST_JOB)?
        .insert((), (newest, in_progress))?;

    Ok(numbers)
}

fn move_row(
    rows: &mut Table<'_, u64, &'static [u8]>,
    from: u64,
    to: u64,
) -> Result<(), StoreError> {
    let row = rows.remove(from)?.map(|row| row.value().to_owned());

    if let Some(row) = row {
        rows.insert(to, row.as_slice())?;
    }

    Ok(())
}

fn change_records(
    write: &WriteTransaction,
    new_numbers: &NewNumbers,
    brought: &[&Job],
    changed_record: impl Fn(&RecordBesideTheHistory<'_>) -> Option<Vec<u8>>,
) -> Result<(), StoreError> {
    let printed = brought
        .iter()
        .map(|job| job.file.as_str())
        .collect::<HashSet<_>>();

    let newest = write.open_table(NEWEST_JOB_OF_FILE)?;
    let jobs = write.open_table(JOBS)?;
    let details = write.open_table(JOB_DETAILS)?;

    let mut files = write.open_table(GCODE_FILES)?;
    let mut changed = Vec::new();

    for entry in files.iter()? {
        let (path, file) = entry?;
        let path = path.value();

        let record = RecordBesideTheHistory {
            file: gcode_file::read(file.value()),
            new_numbers,
            newest_job_if_brought: if printed.contains(path) {
                newest_job_in(&newest, &jobs, &details, path)?
            } else {
                None
            },
        };

        if let Some(json) = changed_record(&record) {
            changed.push((
                path.to_owned(),
                GcodeFile {
                    json,
                    ..record.file
                },
            ));
        }
    }

    for (path, GcodeFile { stamp, uuid, json }) in changed {
        files.insert(
            path.as_str(),
            (
                stamp.reader,
                stamp.size,
                stamp.modified,
                uuid,
                json.as_slice(),
            ),
        )?;
    }

    Ok(())
}

fn add_totals(
    write: &WriteTransaction,
    theirs: JobTotals,
    recorded_by_both: JobTotals,
) -> Result<(), StoreError> {
    let mut remembered = write.open_table(IMPORTED_TOTALS)?;
    let mut totals = write.open_table(JOB_TOTALS)?;

    let last: JobTotals = totals_in(&remembered)?;

    if last == theirs {
        return Ok(());
    }

    let since_the_last_import = if theirs.jobs < last.jobs {
        JobTotals::default()
    } else {
        last
    };
    let added = theirs
        .without(since_the_last_import)
        .without(recorded_by_both);

    let ours: Totals = totals_in(&totals)?;
    let now = serde_json::to_vec(&Totals {
        jobs: ours.jobs.and(added),
        ..ours
    })?;

    totals.insert((), now.as_slice())?;
    remembered.insert((), serde_json::to_vec(&theirs)?.as_slice())?;

    Ok(())
}

#[cfg(test)]
mod tests;
