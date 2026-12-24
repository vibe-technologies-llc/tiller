use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tiller_files::{Files, FilesError, KlippersLog, Root};
use tiller_firmware::Snapshot;
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use crate::ApiError;

const NAMESPACE: &str = "tiller";
const KEY: &str = "klipper";
const USUAL_FOLDER: &str = "klipper";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    folder: PathBuf,
    log: Option<KlippersLog>,
    process: Option<i64>,
}

impl Told {
    pub fn by(snapshot: &Snapshot) -> Option<Self> {
        let info = snapshot.info.as_ref()?;

        let log = snapshot
            .runs_as()
            .filter(|_| !info.log_file.is_empty())
            .map(|written_by| KlippersLog {
                path: info.log_file.clone().into(),
                written_by,
            });

        Some(Self {
            folder: info.klipper_path.clone().into(),
            log,
            process: info.process_id,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct KlippersPlaces {
    folder: Option<PathBuf>,
    pub log: Option<KlippersLog>,
}

impl KlippersPlaces {
    pub fn remembered(store: &Store) -> Self {
        let kept = Namespace::parse(NAMESPACE)
            .and_then(|namespace| store.get(&namespace, &KeyPath::dotted(KEY)?));

        match kept {
            Ok(kept) => serde_json::from_value(kept).unwrap_or_default(),
            Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => Self::default(),

            Err(error) => {
                tracing::warn!(%error, "klipper's folders were not remembered");
                Self::default()
            }
        }
    }

    pub fn remember(&self, store: &Store) -> Result<(), ApiError> {
        let kept = serde_json::to_value(self).map_err(ApiError::UnwritableReply)?;

        store.insert(&Namespace::parse(NAMESPACE)?, &KeyPath::dotted(KEY)?, &kept)?;

        Ok(())
    }
}

#[derive(Debug)]
pub struct WhereKlipperIs {
    configured: Option<PathBuf>,
    home: Option<PathBuf>,
}

impl WhereKlipperIs {
    pub fn new(configured: Option<PathBuf>, home: Option<&Path>) -> Self {
        Self {
            configured,
            home: home.map(Path::to_owned),
        }
    }

    pub fn serve_before_it_says(&self, files: &Files, remembered: &KlippersPlaces) {
        let is_served = self.configured.is_none()
            && remembered
                .folder
                .as_deref()
                .is_some_and(|folder| self.serve_told(files, folder).is_ok());

        if is_served {
            return;
        }

        let usual = || Some(self.home.as_ref()?.join(USUAL_FOLDER));

        if let Some(folder) = self.configured.clone().or_else(usual) {
            files.serve_klipper_where_the_owner_says(&folder);
        }
    }

    pub fn follow(
        &self,
        files: &Files,
        told: &Told,
        before: &KlippersPlaces,
    ) -> (KlippersPlaces, Vec<Root>) {
        let (folder, appeared) = match &self.configured {
            Some(folder) => (
                before.folder.clone(),
                files.serve_klipper_where_the_owner_says(folder),
            ),

            None => match self.serve_told(files, &told.folder) {
                Ok(appeared) => (Some(told.folder.clone()), appeared),

                Err(error) => {
                    tracing::warn!(%error, "the folder klipper names is not served");
                    (before.folder.clone(), Vec::new())
                }
            },
        };

        let log = told.log.clone().filter(|log| {
            files
                .open_klippers_log(log)
                .inspect_err(|error| tracing::warn!(%error, "the log klipper names is not served"))
                .is_ok()
        });

        (KlippersPlaces { folder, log }, appeared)
    }

    fn serve_told(&self, files: &Files, folder: &Path) -> Result<Vec<Root>, FilesError> {
        files.serve_klipper_where_it_says(folder, self.home.as_deref())
    }
}
