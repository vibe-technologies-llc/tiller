use std::collections::HashSet;

use serde_json::Value;
use tiller_protocol::calls::history::{AuxiliaryField, HistoryJob, JobStatus, JobTotals};
use tiller_store::{Ending, Job, JobEnd, Measured};

const TOLD_ELSEWHERE: [&str; 3] = ["filename", "job_id", "print_start_time"];
const LONGEST_NAME: usize = 4096;
const LARGEST_METADATA: usize = 1024 * 1024;
const LARGEST_MEASUREMENTS: usize = 64 * 1024;
const SPOOLS: (&str, &str) = ("spoolman", "spool_ids");

#[derive(Debug, Default, PartialEq)]
pub struct Read {
    pub jobs: Vec<Job>,
    pub unreadable: usize,
    pub without_measurements: usize,
}

pub fn read(theirs: Vec<Value>) -> Read {
    let mut read = Read::default();
    let mut known = HashSet::new();

    for theirs in theirs {
        let Some(job) = serde_json::from_value::<HistoryJob>(theirs)
            .ok()
            .filter(|job| !job.filename.is_empty() && job.filename.len() <= LONGEST_NAME)
        else {
            read.unreadable += 1;
            continue;
        };

        if !known.insert((job.filename.clone(), job.start_time.to_bits())) {
            continue;
        }

        let mut job = as_ours(job);

        if serde_json::to_vec(&job.measured).map_or(0, |bytes| bytes.len()) > LARGEST_MEASUREMENTS {
            job.measured.clear();
            read.without_measurements += 1;
        }

        read.jobs.push(job);
    }

    read
}

pub fn totals(theirs: &JobTotals) -> tiller_store::JobTotals {
    tiller_store::JobTotals {
        jobs: theirs.total_jobs,
        total_duration: theirs.total_time.max(0.0),
        print_duration: theirs.total_print_time.max(0.0),
        filament_used: theirs.total_filament_used.max(0.0),
        longest_total_duration: theirs.longest_job.max(0.0),
        longest_print_duration: theirs.longest_print.max(0.0),
    }
}

fn as_ours(theirs: HistoryJob) -> Job {
    let end = ending_of(theirs.status).map(|how| JobEnd {
        how,
        at: theirs.end_time.filter(|at| *at > 0.0),
    });
    let spools = theirs
        .auxiliary_data
        .iter()
        .find(|field| is_about_spools(field))
        .and_then(|field| serde_json::from_value(field.value.clone()).ok());

    let measured = theirs
        .auxiliary_data
        .into_iter()
        .filter(|field| !is_about_spools(field))
        .map(as_measured)
        .collect();

    let mut metadata = theirs.metadata;

    metadata.retain(|key, _| !TOLD_ELSEWHERE.contains(&key.as_str()));

    if serde_json::to_vec(&metadata).map_or(0, |bytes| bytes.len()) > LARGEST_METADATA {
        metadata.clear();
    }

    Job {
        file: theirs.filename,
        user: theirs.user,
        start: theirs.start_time,
        start_by_klippers_clock: 0.0,
        total_duration: theirs.total_duration.max(0.0),
        print_duration: theirs.print_duration.max(0.0),
        filament_used: theirs.filament_used,
        end,
        metadata,
        spools,
        measured,
    }
}

fn as_measured(theirs: AuxiliaryField) -> Measured {
    Measured {
        provider: theirs.provider,
        name: theirs.name,
        description: theirs.description,
        units: theirs.units,
        value: theirs.value,
        tally: None,
    }
}

fn is_about_spools(field: &AuxiliaryField) -> bool {
    (field.provider.as_str(), field.name.as_str()) == SPOOLS
}

fn ending_of(status: JobStatus) -> Option<Ending> {
    match status {
        JobStatus::InProgress => None,
        JobStatus::Completed => Some(Ending::Completed),
        JobStatus::Cancelled => Some(Ending::Cancelled),
        JobStatus::Error => Some(Ending::Error),
        JobStatus::KlippyShutdown => Some(Ending::KlippyShutdown),
        JobStatus::KlippyDisconnect => Some(Ending::KlippyDisconnect),

        JobStatus::Interrupted | JobStatus::ServerExit | JobStatus::Unrecognised => {
            Some(Ending::Interrupted)
        }
    }
}
