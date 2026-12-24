use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use tiller_files::{FileVersion, Files, Picture, RelativePath};
use tiller_protocol::calls::files::{GcodeDetails, GcodeMetadata, ThumbnailInfo};
use tiller_store::{
    GcodeFile, GcodeStamp, Job, NewNumbers, RecordBesideTheHistory, Store, StoreError,
};
use uuid::Uuid;

use crate::ApiError;

const READER: u32 = 6;
const OWES_PICTURES: u32 = 1 << 31;

const LAST_JOB: &str = "last_job";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LastJob {
    pub id: String,
    pub start: f64,
}

#[derive(Serialize)]
pub struct Keeping<'a, M> {
    pub metadata: &'a M,
    pub pictures: &'a [Picture],
    #[serde(skip_serializing_if = "<[Picture]>::is_empty")]
    pub kept_out: &'a [Picture],
    pub last_job: Option<LastJob>,
}

#[derive(Deserialize)]
struct Contents {
    metadata: GcodeDetails,
    pictures: Vec<Picture>,
    #[serde(default)]
    kept_out: Vec<Picture>,
    #[serde(default)]
    last_job: Option<LastJob>,
}

pub fn stamp_of(version: FileVersion, kept_out: &[Picture]) -> GcodeStamp {
    GcodeStamp {
        reader: if kept_out.is_empty() {
            READER
        } else {
            READER | OWES_PICTURES
        },
        size: version.size,
        modified: version.modified,
    }
}

pub fn is_of(stamp: &GcodeStamp, version: FileVersion) -> bool {
    is_by_this_reader(stamp) && was_made_of(stamp, version)
}

pub fn is_by_this_reader(stamp: &GcodeStamp) -> bool {
    stamp.reader & !OWES_PICTURES == READER
}

pub fn owes_pictures(stamp: &GcodeStamp) -> bool {
    stamp.reader == READER | OWES_PICTURES
}

fn was_made_of(stamp: &GcodeStamp, version: FileVersion) -> bool {
    stamp.size == version.size && stamp.modified.to_bits() == version.modified.to_bits()
}

pub fn details_of(path: &RelativePath, file: &GcodeFile) -> Result<GcodeDetails, StoreError> {
    let Contents {
        metadata,
        pictures,
        last_job,
        ..
    } = serde_json::from_slice(&file.json)?;
    let (job_id, print_start_time) = last_job.map(|job| (job.id, job.start)).unzip();

    Ok(GcodeDetails {
        uuid: Some(Uuid::from_u128(file.uuid).to_string()),
        thumbnails: pictures
            .iter()
            .filter_map(|picture| {
                Some(ThumbnailInfo {
                    width: picture.width,
                    height: picture.height,
                    size: picture.size,
                    relative_path: picture.name_for(path)?,
                })
            })
            .collect(),
        job_id,
        print_start_time,
        ..metadata
    })
}

pub fn metadata_of(
    path: &RelativePath,
    version: FileVersion,
    details: GcodeDetails,
) -> GcodeMetadata {
    GcodeMetadata {
        filename: path.to_string(),
        size: version.size,
        modified: version.modified,
        details,
    }
}

pub fn pictures_of(file: Option<&GcodeFile>) -> Vec<Picture> {
    file.and_then(kept_in).map_or_default(|kept| kept.pictures)
}

pub fn last_job_of(file: &GcodeFile, version: FileVersion) -> Option<LastJob> {
    was_made_of(&file.stamp, version)
        .then(|| kept_in(file))
        .flatten()?
        .last_job
}

pub fn last_job_in_the_history(
    store: &Store,
    path: &RelativePath,
    version: FileVersion,
) -> Result<Option<LastJob>, StoreError> {
    let newest = store.newest_job_of(&path.to_string())?;

    Ok(newest.and_then(|(id, job)| print_of(version.size, version.modified, id, &job)))
}

fn print_of(size: u64, modified: f64, id: u64, job: &Job) -> Option<LastJob> {
    let told = |key| job.metadata.get(key);
    let is_of_this_version = told("size").and_then(Value::as_u64) == Some(size)
        && told("modified")
            .and_then(Value::as_f64)
            .is_some_and(|then| then.to_bits() == modified.to_bits());

    is_of_this_version.then(|| LastJob {
        id: uid_of(id),
        start: job.start,
    })
}

pub fn after_an_import(record: &RecordBesideTheHistory<'_>) -> Option<Vec<u8>> {
    let RecordBesideTheHistory {
        file: GcodeFile { stamp, json, .. },
        new_numbers,
        newest_job_if_brought,
    } = record;

    let mut contents = serde_json::from_slice::<Map<String, Value>>(json).ok()?;

    let known = contents
        .get(LAST_JOB)
        .and_then(|job| LastJob::deserialize(job).ok());
    let brought = newest_job_if_brought
        .as_ref()
        .and_then(|(id, job)| print_of(stamp.size, stamp.modified, *id, job))
        .filter(|brought| {
            known
                .as_ref()
                .is_none_or(|known| known.start < brought.start)
        });

    let last = brought.or_else(|| renumbered(known.as_ref()?, new_numbers))?;

    contents.insert(LAST_JOB.to_owned(), json!(last));

    serde_json::to_vec(&contents).ok()
}

fn renumbered(job: &LastJob, numbers: &NewNumbers) -> Option<LastJob> {
    let new = numbers.get(&number_in(&job.id)?)?;

    Some(LastJob {
        id: uid_of(*new),
        start: job.start,
    })
}

pub fn uid_of(number: u64) -> String {
    format!("{number:06X}")
}

fn number_in(uid: &str) -> Option<u64> {
    u64::from_str_radix(uid, 16).ok()
}

fn kept_in(file: &GcodeFile) -> Option<Contents> {
    serde_json::from_slice(&file.json).ok()
}

pub struct Record {
    path: RelativePath,
    version: FileVersion,
    file: GcodeFile,
}

impl Record {
    pub fn find(
        store: &Store,
        files: &Files,
        path: &RelativePath,
    ) -> Result<Option<Self>, ApiError> {
        let Some(version) = files.gcode_version(path)? else {
            return Ok(None);
        };

        let found = store.gcode_files([path.to_string().as_str()])?;

        Ok(found
            .into_iter()
            .flatten()
            .find(|file| is_of(&file.stamp, version))
            .map(|file| Self {
                path: path.clone(),
                version,
                file,
            }))
    }

    pub fn metadata(&self) -> Result<GcodeMetadata, StoreError> {
        Ok(metadata_of(
            &self.path,
            self.version,
            details_of(&self.path, &self.file)?,
        ))
    }

    pub fn uuid(&self) -> u128 {
        self.file.uuid
    }

    pub fn version(&self) -> FileVersion {
        self.version
    }

    pub fn pictures_with_those_kept_out(&self) -> Vec<Picture> {
        kept_in(&self.file).map_or_default(|kept| [kept.pictures, kept.kept_out].concat())
    }

    pub fn note_last_job(mut self, store: &Store, job: &LastJob) -> Result<(), StoreError> {
        if last_job_of(&self.file, self.version).as_ref() == Some(job) {
            return Ok(());
        }

        let mut kept: Map<String, Value> = serde_json::from_slice(&self.file.json)?;

        kept.insert(LAST_JOB.to_owned(), json!(job));
        self.file.json = serde_json::to_vec(&kept)?;

        store.keep_gcode_files(&[(self.path.to_string(), Some(self.file))])
    }
}
