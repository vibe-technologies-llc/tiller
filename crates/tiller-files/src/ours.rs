use std::{
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
};

use rustix::fs::FileType;

use crate::{
    Access, Address, Files, RelativePath,
    handle::{Handle, Identity, kind},
    known::Item,
    listing::GCODE_ROOT,
    picture::PICTURE_FOLDER,
    scratch::is_scratch,
    standing::Standing,
};

#[derive(Debug)]
pub enum Step {
    Placed(PathBuf),
    Opened(PathBuf),
    Removed(PathBuf),
    Moved { from: PathBuf, to: PathBuf },
}

impl Files {
    pub(crate) fn as_ours<T>(
        &self,
        step: Step,
        work: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        let _unseen_by_the_watch = self.telling.read();

        let done = work()?;

        self.note(step);

        Ok(done)
    }

    pub(crate) fn note(&self, step: Step) {
        if self.known.lock().is_none() {
            return;
        }

        let placed = match &step {
            Step::Placed(real) | Step::Opened(real) => self.everything_at(real),
            Step::Moved { from, to } if !self.is_known(from) => self.everything_at(to),
            Step::Moved { .. } | Step::Removed(_) => Vec::new(),
        };

        let mut known = self.known.lock();

        let Some(known) = known.as_mut() else {
            return;
        };

        match step {
            Step::Placed(real) | Step::Removed(real) => known.remove(&real),
            Step::Moved { from, to } => known.rename_for_us(from, to),

            Step::Opened(real) => {
                known.remove(&real);
                known.open(real);
            }
        }

        known.extend(placed);
    }

    fn is_known(&self, real: &Path) -> bool {
        self.known
            .lock()
            .as_ref()
            .is_some_and(|known| known.get(real).is_some())
    }

    fn everything_at(&self, real: &Path) -> Vec<(PathBuf, Item)> {
        let Some(item) = self.look(real) else {
            return Vec::new();
        };

        let mut found = if item.is_a_folder_itself() {
            self.everything_in(real, usize::MAX)
        } else {
            Vec::new()
        };

        found.push((real.to_owned(), item));

        found
    }

    pub(crate) fn everything_in(&self, folder: &Path, enough: usize) -> Vec<(PathBuf, Item)> {
        let mut found = Vec::new();
        let mut waiting = vec![folder.to_owned()];

        while let Some(folder) = waiting.pop()
            && found.len() <= enough
        {
            let below = self.contents(&folder);

            waiting.extend(
                below
                    .iter()
                    .filter(|(_, item)| item.is_a_folder_itself())
                    .map(|(path, _)| path.clone()),
            );
            found.extend(below);
        }

        found
    }

    fn contents(&self, folder: &Path) -> Vec<(PathBuf, Item)> {
        let Some(handle) = open_exactly(folder) else {
            return Vec::new();
        };

        handle
            .names()
            .unwrap_or_default()
            .iter()
            .filter_map(|name| Some((folder.join(name), self.look_in(&handle, name)?)))
            .collect()
    }

    pub(crate) fn look(&self, real: &Path) -> Option<Item> {
        self.look_in(&open_exactly(real.parent()?)?, real.file_name()?)
    }

    fn look_in(&self, folder: &Handle, name: &OsStr) -> Option<Item> {
        if !self.is_watched(&folder.real().join(name)) {
            return None;
        }

        let itself = folder.stat_of(name).ok()??;
        let seen = self
            .look_at(folder, Access::ReadWrite, name.to_str()?)
            .ok()??;

        Some(Item {
            identity: Identity::of(&itself),
            is_link: kind(&itself) == FileType::Symlink,
            is_folder: seen.is_folder,
            info: seen.info,
        })
    }

    pub(crate) fn is_watched(&self, real: &Path) -> bool {
        self.standing(real) == Standing::Open(Access::ReadWrite)
            && !real.file_name().is_some_and(is_scratch)
            && !self.is_among_pictures(real)
    }

    fn is_among_pictures(&self, real: &Path) -> bool {
        self.root(GCODE_ROOT)
            .ok()
            .and_then(|root| real.strip_prefix(root.folder()).ok())
            .is_some_and(|inside| inside.iter().any(|name| name == PICTURE_FOLDER))
    }

    pub(crate) fn address_of(&self, real: &Path) -> Option<Address> {
        self.roots()
            .iter()
            .filter_map(|root| Some((root, real.strip_prefix(root.folder()).ok()?)))
            .min_by_key(|(_, inside)| inside.components().count())
            .map(|(root, inside)| Address::new(root.name(), RelativePath::from_real(inside)))
    }
}

pub fn open_exactly(folder: &Path) -> Option<Handle> {
    Handle::open(folder)
        .ok()
        .filter(|handle| handle.is_folder() && handle.real() == folder)
}
