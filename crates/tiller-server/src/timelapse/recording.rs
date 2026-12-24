use serde::{Deserialize, Serialize};
use tiller_store::{Job, KeyPath, Namespace, Store, StoreError};

const NAMESPACE: &str = "tiller";
const KEY: &str = "timelapse";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Recording {
    pub id: u64,
    pub job: Job,
    #[serde(default)]
    pub missed: u32,
    #[serde(default)]
    pub is_over: bool,
    #[serde(default)]
    pub is_wanted: bool,
    #[serde(default)]
    pub is_called_by_macro: bool,
    #[serde(default)]
    pub times_cut_short: u32,
    #[serde(skip)]
    pub frames: u32,
    #[serde(skip)]
    pub bytes: u64,
}

impl Recording {
    pub fn of(id: u64, job: Job) -> Self {
        Self {
            id,
            job,
            missed: 0,
            is_over: false,
            is_wanted: false,
            is_called_by_macro: false,
            times_cut_short: 0,
            frames: 0,
            bytes: 0,
        }
    }

    pub fn waits_for_its_video(&self) -> bool {
        self.is_over && self.is_wanted
    }

    pub fn file_name(&self) -> &str {
        let file = &self.job.file;

        file.rsplit_once('/').map_or(file, |(_, name)| name)
    }
}

pub fn kept_in(store: &Store) -> Vec<Recording> {
    let kept = key().and_then(|(namespace, key)| store.get(&namespace, &key));

    match kept {
        Ok(kept) => serde_json::from_value(kept)
            .inspect_err(|error| tracing::warn!(%error, "which frames are kept was not read"))
            .unwrap_or_default(),

        Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => Vec::new(),

        Err(error) => {
            tracing::warn!(%error, "which frames are kept was not read");
            Vec::new()
        }
    }
}

pub fn keep(store: &Store, recordings: &[Recording]) -> Result<(), StoreError> {
    let (namespace, key) = key()?;

    store.insert(&namespace, &key, &serde_json::to_value(recordings)?)
}

fn key() -> Result<(Namespace, KeyPath), StoreError> {
    Ok((
        Namespace::parse(NAMESPACE)?,
        KeyPath::listed(vec![KEY.to_owned()])?,
    ))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn a_recording_of_the_first_version_is_still_read() {
        let written = json!([{
            "id": 4,
            "job": {
                "file": "plates/benchy.gcode",
                "user": null,
                "start": 1.0,
                "start_by_klippers_clock": 2.0,
                "total_duration": 3.0,
                "print_duration": 3.0,
                "filament_used": 4.0,
                "end": null
            }
        }]);

        let read = serde_json::from_value::<Vec<Recording>>(written).unwrap();

        assert_eq!(read[0].id, 4);
        assert_eq!(read[0].file_name(), "benchy.gcode");
        assert!(!read[0].waits_for_its_video());
    }

    #[test]
    fn a_store_without_recordings_has_none() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path(), tiller_store::Bounds::default()).unwrap();

        assert_eq!(kept_in(&store), Vec::new());

        store
            .insert(&key().unwrap().0, &key().unwrap().1, &Value::Null)
            .unwrap();

        assert_eq!(kept_in(&store), Vec::new());
    }
}
