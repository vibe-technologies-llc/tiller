use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use rustix::fs::{FileType, Stat};
use serde::{Deserialize, Serialize};

use crate::{
    Access, Download, Files, FilesError, Reserved, Root,
    handle::{Handle, Identity, is_missing, kind},
    ours::Step,
    places::Places,
};

const RESERVED_AS: &str = "klipper";
const SERVED: [(&str, &str); 2] = [("config_examples", "config"), ("docs", "docs")];
const WHAT_MAKES_IT_KLIPPER: &str = "klippy/klippy.py";
const ENDING_OF_A_LOG: &str = "log";
const ADMINISTRATOR: u32 = 0;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KlippersLog {
    pub path: PathBuf,
    pub written_by: u32,
}

impl KlippersLog {
    fn may_belong_to(&self, owner: u32) -> bool {
        self.written_by == owner || self.written_by == ADMINISTRATOR
    }

    fn may_be(&self, found: &Stat) -> bool {
        kind(found) == FileType::RegularFile && self.may_belong_to(found.st_uid)
    }

    fn not_a_log(&self) -> FilesError {
        FilesError::NotKlippersLog(self.path.clone())
    }

    fn missing(&self) -> FilesError {
        FilesError::NoKlippersLog(self.path.clone())
    }
}

#[derive(Debug)]
pub struct LogToRoll {
    folder: Handle,
    name: OsString,
    log: KlippersLog,
}

impl LogToRoll {
    pub fn roll_over(&self, stamp: &str) -> Result<(), FilesError> {
        let found = self
            .folder
            .stat_of(&self.name)
            .map_err(FilesError::at(&self.log.path))?
            .ok_or_else(|| self.log.missing())?;

        if !self.log.may_be(&found) {
            return Err(self.log.not_a_log());
        }

        let mut rolled = self.name.clone();

        rolled.push(".");
        rolled.push(stamp);

        self.folder
            .rename_to_a_new_name(&self.name, &rolled)
            .map_err(|error| self.why_not_renamed(error, &rolled))?;

        let _ = self.folder.sync();

        Ok(())
    }

    fn why_not_renamed(&self, error: io::Error, rolled: &OsStr) -> FilesError {
        if error.kind() == io::ErrorKind::AlreadyExists {
            FilesError::AlreadyExists(rolled.to_string_lossy().into_owned())
        } else {
            FilesError::at(&self.log.path)(error)
        }
    }
}

impl Files {
    pub fn serve_klipper_where_the_owner_says(&self, folder: &Path) -> Vec<Root> {
        self.serve_klipper(Places::settled(roots_in(folder), [reserved_at(folder)]))
    }

    pub fn serve_klipper_where_it_says(
        &self,
        said: &Path,
        home: Option<&Path>,
    ) -> Result<Vec<Root>, FilesError> {
        let folder = said
            .is_absolute()
            .then(|| fs::canonicalize(said).ok())
            .flatten()
            .filter(|folder| folder.join(WHAT_MAKES_IT_KLIPPER).is_file())
            .ok_or_else(|| FilesError::NotKlipper(said.to_owned()))?;

        let holds_the_home = home
            .and_then(|home| fs::canonicalize(home).ok())
            .is_some_and(|home| home.starts_with(&folder));

        if holds_the_home || self.own.is_partly_in(&folder) || self.own.reserves(&folder) {
            return Err(FilesError::MoreThanKlipper(folder));
        }

        let mut places = Places::settled(roots_in(&folder), [reserved_at(&folder)]);

        places
            .roots
            .retain(|root| root.folder().starts_with(&folder));

        Ok(self.serve_klipper(places))
    }

    fn serve_klipper(&self, places: Places) -> Vec<Root> {
        let _unseen_by_the_watch = self.telling.read();

        let before = self.klippers();

        if *before == places {
            return Vec::new();
        }

        let places = Arc::new(places);

        *self.klippers.write() = places.clone();

        for reserved in &places.reserved {
            self.note(Step::Removed(reserved.path.clone()));
        }

        for given_up in &before.reserved {
            if !places.reserved.contains(given_up) {
                self.note(Step::Opened(given_up.path.clone()));
            }
        }

        places
            .roots
            .iter()
            .filter(|root| !before.roots.contains(root))
            .cloned()
            .collect()
    }

    pub fn open_klippers_log(&self, log: &KlippersLog) -> Result<Download, FilesError> {
        let handle = self.hold_klippers_log(log)?;
        let name = log.path.file_name().unwrap_or_default().to_string_lossy();

        Download::of(&handle, name.into_owned()).map_err(FilesError::at(&log.path))
    }

    pub fn find_klippers_log_to_roll(&self, log: &KlippersLog) -> Result<LogToRoll, FilesError> {
        let held = self.hold_klippers_log(log).map_err(|error| match error {
            FilesError::Io { source, .. } if is_missing(&source) => log.missing(),
            error => error,
        })?;
        let (Some(parent), Some(name)) = (held.real().parent(), held.real().file_name()) else {
            return Err(log.not_a_log());
        };

        let folder = Handle::open(parent).map_err(FilesError::at(&log.path))?;
        let found = folder.stat_of(name).map_err(FilesError::at(&log.path))?;

        if found.map(|found| Identity::of(&found)) != Some(held.identity()) {
            return Err(log.missing());
        }

        Ok(LogToRoll {
            folder,
            name: name.to_owned(),
            log: log.clone(),
        })
    }

    fn hold_klippers_log(&self, log: &KlippersLog) -> Result<Handle, FilesError> {
        if !log.path.is_absolute() {
            return Err(log.not_a_log());
        }

        let handle = Handle::open(&log.path).map_err(FilesError::at(&log.path))?;
        let real = handle.real();

        let is_a_log = log.may_be(handle.stat())
            && [log.path.as_path(), real].into_iter().all(is_named_a_log)
            && !self.own.reserves(real);

        if !is_a_log {
            return Err(log.not_a_log());
        }

        Ok(handle)
    }
}

fn roots_in(folder: &Path) -> [Root; 2] {
    SERVED.map(|(name, inside)| Root::new(name, folder.join(inside), Access::ReadOnly))
}

fn reserved_at(folder: &Path) -> Reserved {
    Reserved::new(RESERVED_AS, folder)
}

fn is_named_a_log(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ending| ending == ENDING_OF_A_LOG)
}
