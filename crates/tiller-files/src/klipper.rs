use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use crate::{
    Access, Download, Files, FilesError, Reserved, Root, handle::Handle, ours::Step, places::Places,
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
        let not_a_log = || FilesError::NotKlippersLog(log.path.clone());

        if !log.path.is_absolute() {
            return Err(not_a_log());
        }

        let handle = Handle::open(&log.path).map_err(FilesError::at(&log.path))?;
        let real = handle.real();

        let is_a_log = handle.is_file()
            && log.may_belong_to(handle.stat().st_uid)
            && [log.path.as_path(), real].into_iter().all(is_named_a_log)
            && !self.own.reserves(real);

        if !is_a_log {
            return Err(not_a_log());
        }

        let name = log.path.file_name().unwrap_or_default().to_string_lossy();

        Download::of(&handle, name.into_owned()).map_err(FilesError::at(&log.path))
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
