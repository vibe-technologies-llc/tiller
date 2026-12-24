use std::{
    ffi::{CStr, OsStr, OsString},
    fs::{self, File},
    hash::{BuildHasher as _, RandomState},
    io,
    os::unix::ffi::OsStrExt as _,
    path::PathBuf,
    sync::atomic::Ordering,
};

use rustix::fs::{AtFlags, FileType, Mode, mkdirat, renameat, symlinkat, unlinkat};

use crate::{
    Access, Files, FilesError,
    handle::{Handle, kind},
    ours::Step,
    spot::Spot,
};

const PREFIX: &str = ".tiller-";
const SUFFIX: &str = ".part";

pub const FOR_EVERYONE: Mode = Mode::RWXU.union(Mode::RWXG).union(Mode::RWXO);
pub fn is_scratch(name: &OsStr) -> bool {
    name.as_bytes().starts_with(PREFIX.as_bytes())
}

pub fn name_of_this_run() -> String {
    format!("{PREFIX}{:016x}-", RandomState::new().hash_one(()))
}

#[derive(Debug)]
pub struct Scratch {
    folder: Handle,
    name: OsString,
    kind: FileType,
    settled: bool,
}

impl Scratch {
    pub fn folder(&self) -> &Handle {
        &self.folder
    }

    pub fn name(&self) -> &OsStr {
        &self.name
    }

    pub fn become_the(mut self, spot: &Spot, files: &Files) -> io::Result<()> {
        files.as_ours(Step::Placed(spot.real()), || {
            spot.take_over(&self.folder, &self.name)
        })?;

        self.settled = true;

        let _ = spot.folder.sync();

        Ok(())
    }

    pub fn take_the_name(mut self, name: &OsStr) -> io::Result<()> {
        renameat(&self.folder, &self.name, &self.folder, name)?;

        self.settled = true;

        Ok(())
    }

    pub fn remove(mut self) -> io::Result<()> {
        self.settled = true;

        self.erase()
    }

    fn erase(&self) -> io::Result<()> {
        erase(&self.folder, &self.name, self.kind)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !self.settled {
            let _ = self.erase();
        }
    }
}

fn erase(folder: &Handle, name: &OsStr, kind: FileType) -> io::Result<()> {
    if kind == FileType::Directory {
        fs::remove_dir_all(folder.path_of(name))
    } else {
        Ok(unlinkat(folder, name, AtFlags::empty())?)
    }
}

impl Files {
    pub(crate) fn scratch_file(&self, folder: &Handle) -> io::Result<(Scratch, File)> {
        let scratch = self.scratch(folder, FileType::RegularFile)?;

        let file = scratch.folder.create(&scratch.name)?;

        Ok((scratch, file))
    }

    pub(crate) fn scratch_link(&self, folder: &Handle, target: &CStr) -> io::Result<Scratch> {
        let scratch = self.scratch(folder, FileType::Symlink)?;

        symlinkat(target, &scratch.folder, &scratch.name)?;

        Ok(scratch)
    }

    pub(crate) fn scratch_folder(&self, folder: &Handle) -> io::Result<(Scratch, Handle)> {
        let scratch = self.scratch(folder, FileType::Directory)?;

        mkdirat(&scratch.folder, &scratch.name, FOR_EVERYONE)?;

        let opened = scratch.folder.open_below(&scratch.name)?;

        Ok((scratch, opened))
    }

    pub(crate) fn set_aside(&self, spot: &Spot, kind: FileType) -> io::Result<Scratch> {
        self.scratch_out_of(&spot.folder, &spot.name, kind)
    }

    pub(crate) fn scratch_out_of(
        &self,
        folder: &Handle,
        name: &OsStr,
        kind: FileType,
    ) -> io::Result<Scratch> {
        let mut scratch = self.scratch(folder, kind)?;

        scratch.settled = true;

        renameat(folder, name, &scratch.folder, &scratch.name)?;

        scratch.settled = false;

        Ok(scratch)
    }

    fn scratch(&self, folder: &Handle, kind: FileType) -> io::Result<Scratch> {
        let number = self.scratches.fetch_add(1, Ordering::Relaxed);

        Ok(Scratch {
            folder: folder.open_below("")?,
            name: format!("{}{number}{SUFFIX}", self.run).into(),
            kind,
            settled: false,
        })
    }

    pub fn sweep(&self) -> Result<usize, FilesError> {
        let mut swept = 0;

        for root in self
            .roots()
            .iter()
            .filter(|root| root.access() == Access::ReadWrite)
        {
            let top = Handle::open(root.folder()).map_err(FilesError::at(root.folder()))?;
            let mut waiting = vec![PathBuf::new()];

            while let Some(below) = waiting.pop() {
                let Ok(folder) = top.open_below(&below) else {
                    continue;
                };

                if !folder.real().starts_with(top.real()) {
                    continue;
                }

                for name in folder.names().unwrap_or_default() {
                    let Ok(Some(stat)) = folder.stat_of(&name) else {
                        continue;
                    };

                    if self.was_left_behind(&name) {
                        swept += usize::from(erase(&folder, &name, kind(&stat)).is_ok());
                    } else if kind(&stat) == FileType::Directory {
                        waiting.push(below.join(name));
                    }
                }
            }
        }

        Ok(swept)
    }

    fn was_left_behind(&self, name: &OsStr) -> bool {
        is_scratch(name)
            && name.as_bytes().ends_with(SUFFIX.as_bytes())
            && !name.as_bytes().starts_with(self.run.as_bytes())
    }
}
