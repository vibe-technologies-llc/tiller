mod klipper;

use std::{error::Error as _, path::Path, sync::Arc};

use parking_lot::Mutex;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};
use tiller_config::{ConfigFile, FilesSection};
use tiller_files::{Access, Files, FilesError, KlippersLog, Linked, Reserved, Root, Usage};
use tokio::{sync::Semaphore, task::spawn_blocking};

use self::klipper::WhereKlipperIs;
pub use self::klipper::{KlippersPlaces, Told};
use crate::{ApiError, Limits, timelapse};

pub const GCODES: &str = "gcodes";

pub const NOT_IN_A_PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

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
    where_klipper_is: WhereKlipperIs,
    klippers: Mutex<KlippersPlaces>,
    long: Arc<Semaphore>,
    warnings: Mutex<Vec<String>>,
}

pub(crate) fn linked_folders(file: &ConfigFile, home: Option<&Path>) -> Result<Linked, FilesError> {
    let section = &file.config.files;
    let (roots, reserved) = places_in(section);

    let never_held = [home, file.path.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();

    Linked::apart_from(&section.linked, &roots, &reserved, &never_held)
}

fn places_in(section: &FilesSection) -> (Vec<Root>, Vec<Reserved>) {
    let Some(data) = section.data_folder() else {
        return Default::default();
    };

    let roots = vec![
        Root::new(GCODES, data.join("gcodes"), Access::ReadWrite),
        Root::new("config", data.join("config"), Access::ReadWrite),
        Root::new("logs", data.join("logs"), Access::ReadOnly),
        Root::new(timelapse::ROOT, data.join("timelapse"), Access::ReadWrite),
        Root::new(
            timelapse::FRAMES,
            data.join("timelapse_frames"),
            Access::ReadOnly,
        )
        .made_if_missing(),
    ];
    let reserved = RESERVED_IN_DATA
        .map(|(name, path)| Reserved::new(name, data.join(path)))
        .to_vec();

    (roots, reserved)
}

impl FileWork {
    pub(crate) fn new(
        file: &ConfigFile,
        home: Option<&Path>,
        remembered: KlippersPlaces,
        limits: &Limits,
        usage: Arc<dyn Usage>,
    ) -> Result<Self, FilesError> {
        let section = &file.config.files;
        let linked = linked_folders(file, home)?;
        let (roots, reserved) = places_in(section);

        let warnings = linked
            .missing()
            .map(|error| error.to_string())
            .inspect(|warning| tracing::warn!("{warning}"))
            .collect();

        let files = Files::open(roots, reserved, usage)
            .following_links_into(linked)
            .unpacking_at_most(limits.upload_bytes)
            .labelling_objects(section.enable_object_processing);

        files.leave_free(limits.left_free_on_disk);

        let where_klipper_is = WhereKlipperIs::new(section.klipper.clone(), home);

        where_klipper_is.serve_before_it_says(&files, &remembered);

        Ok(Self {
            files: Arc::new(files),
            where_klipper_is,
            klippers: Mutex::new(remembered),
            long: Arc::new(Semaphore::new(limits.long_file_work)),
            warnings: Mutex::new(warnings),
        })
    }

    pub fn all(&self) -> &Arc<Files> {
        &self.files
    }

    pub(crate) fn klippers_log(&self) -> Option<KlippersLog> {
        self.klippers.lock().log.clone()
    }

    pub(crate) fn follow_klipper(&self, told: &Told) -> (Option<KlippersPlaces>, Vec<Root>) {
        let before = self.klippers.lock().clone();
        let (now, appeared) = self.where_klipper_is.follow(&self.files, told, &before);

        self.klippers.lock().clone_from(&now);

        ((now != before).then_some(now), appeared)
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
