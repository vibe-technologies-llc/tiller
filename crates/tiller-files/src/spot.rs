use std::{
    ffi::{OsStr, OsString},
    io,
    path::PathBuf,
};

use rustix::fs::{AtFlags, FileType, Stat, renameat, unlinkat};

use crate::{
    Access, Address, FilesError,
    handle::{Handle, Identity, kind},
};

#[derive(Debug)]
pub struct Spot {
    pub folder: Handle,
    pub name: OsString,
    pub address: Address,
    pub access: Access,
}

impl Spot {
    pub fn real(&self) -> PathBuf {
        self.folder.real().join(&self.name)
    }

    pub fn stat(&self) -> Result<Option<Stat>, FilesError> {
        self.folder
            .stat_of(&self.name)
            .map_err(FilesError::at(self.address.to_string()))
    }

    pub fn holds(&self, identity: Identity) -> Result<bool, FilesError> {
        Ok(self
            .stat()?
            .is_some_and(|stat| Identity::of(&stat) == identity))
    }

    pub fn leads_to_a_folder(&self, stat: &Stat) -> bool {
        match kind(stat) {
            FileType::Directory => true,

            FileType::Symlink => self
                .folder
                .open_below(&self.name)
                .is_ok_and(|target| target.is_folder()),

            _ => false,
        }
    }

    pub fn writable(
        self,
        refusal: impl FnOnce(&Address) -> FilesError,
    ) -> Result<Self, FilesError> {
        match self.access {
            Access::ReadWrite => Ok(self),
            Access::ReadOnly => Err(refusal(&self.address)),
        }
    }

    pub fn fit_for_something_new(self) -> Result<Self, FilesError> {
        let name = self.address.path.name().unwrap_or_default();

        if name.contains(char::is_control) {
            return Err(FilesError::UnfitName(name.to_owned()));
        }

        Ok(self)
    }

    pub fn unlink(&self, flags: AtFlags) -> io::Result<()> {
        unlinkat(&self.folder, &self.name, flags)?;

        Ok(())
    }

    pub fn take_over(&self, folder: &Handle, name: &OsStr) -> io::Result<()> {
        renameat(folder, name, &self.folder, &self.name)?;

        Ok(())
    }
}
