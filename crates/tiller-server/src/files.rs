use std::{error::Error as _, sync::Arc};

use parking_lot::Mutex;
use tiller_config::FilesSection;
use tiller_files::{Access, Files, FilesError, Reserved, Root, Usage};
use tokio::{sync::Semaphore, task::spawn_blocking};

use crate::ApiError;

pub const GCODES: &str = "gcodes";

const RESERVED_IN_DATA: [(&str, &str); 7] = [
    ("database", "database"),
    ("certs", "certs"),
    ("systemd", "systemd"),
    ("backup", "backup"),
    ("backups", "backups"),
    ("store", "tiller.redb"),
    ("secrets", "moonraker.secrets"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Quick,
    Long,
}

pub struct FileWork {
    files: Arc<Files>,
    long: Arc<Semaphore>,
    warnings: Mutex<Vec<String>>,
}

impl FileWork {
    pub(crate) fn new(section: &FilesSection, long_at_once: usize, usage: Arc<dyn Usage>) -> Self {
        let mut roots = Vec::new();
        let mut reserved = Vec::new();

        if let Some(data) = section.data_folder() {
            roots.extend([
                Root::new(GCODES, data.join("gcodes"), Access::ReadWrite),
                Root::new("config", data.join("config"), Access::ReadWrite),
                Root::new("logs", data.join("logs"), Access::ReadOnly),
            ]);
            reserved
                .extend(RESERVED_IN_DATA.map(|(name, path)| Reserved::new(name, data.join(path))));
        }

        if let Some(klipper) = section.klipper_folder() {
            roots.extend([
                Root::new("config_examples", klipper.join("config"), Access::ReadOnly),
                Root::new("docs", klipper.join("docs"), Access::ReadOnly),
            ]);
            reserved.push(Reserved::new("klipper", klipper));
        }

        Self {
            files: Arc::new(Files::open(roots, reserved, usage)),
            long: Arc::new(Semaphore::new(long_at_once)),
            warnings: Mutex::default(),
        }
    }

    pub fn all(&self) -> &Arc<Files> {
        &self.files
    }

    pub(crate) fn warn(&self, error: &FilesError) {
        tracing::warn!(%error, cause = error.source(), "changes made elsewhere go unnoticed");

        self.warnings.lock().push(error.to_string());
    }

    pub(crate) fn warnings(&self) -> Vec<String> {
        self.warnings.lock().clone()
    }

    pub(crate) fn root_names(&self) -> Vec<String> {
        self.files
            .roots()
            .iter()
            .map(|root| root.name().to_owned())
            .collect()
    }

    pub(crate) async fn run<T, F>(&self, pace: Pace, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Arc<Files>) -> Result<T, FilesError> + Send + 'static,
    {
        let turn = match pace {
            Pace::Quick => None,
            Pace::Long => self.long.clone().acquire_owned().await.ok(),
        };

        let files = self.files.clone();

        let done = spawn_blocking(move || {
            let _turn = turn;

            work(&files).inspect_err(|error| {
                if let Some(cause) = error.source() {
                    tracing::warn!(%cause, "work on files failed");
                }
            })
        });

        Ok(done.await.map_err(|_| ApiError::HandlerPanicked)??)
    }

    pub(crate) fn sweep(&self) {
        for root in self.files.roots() {
            tracing::info!(
                root = root.name(),
                folder = %root.folder().display(),
                access = ?root.access(),
                "serving files"
            );
        }

        match self.files.sweep() {
            Ok(0) => {}
            Ok(swept) => tracing::info!(swept, "removed what an earlier run left unfinished"),
            Err(error) => tracing::warn!(%error, "could not look for unfinished uploads"),
        }
    }
}
