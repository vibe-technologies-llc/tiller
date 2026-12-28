use std::{
    fs::{File, FileTimes, Metadata, Permissions},
    io,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use rustix::fs::{FileType, Stat, mkdirat, readlinkat, symlinkat};

use crate::{
    Access, Action, Address, Change, Files, FilesError,
    files::Found,
    handle::{Handle, kind},
    ours::Step,
    scratch::{FOR_EVERYONE, Scratch, is_scratch},
    spot::Spot,
};

const ALL_PERMISSIONS: u32 = 0o777;

impl Files {
    pub fn move_item(&self, source: &Address, destination: &Address) -> Result<Change, FilesError> {
        let read_only = |address: &Address| FilesError::DestinationReadOnly(address.root.clone());

        if self.root(&destination.root)?.access() == Access::ReadOnly {
            return Err(read_only(destination));
        }

        let from = self
            .spot(source)?
            .writable(|address| FilesError::SourceReadOnly(address.root.clone()))?;

        let missing = || FilesError::Missing(source.to_string());
        let stat = from.stat()?.ok_or_else(missing)?;

        self.has_reserved_below(&from.real())?;

        let into = match self.existing_folder(destination)? {
            Some(folder) => {
                let into = self.inside(folder, destination, source)?;

                if into.stat()?.is_some() {
                    return Err(FilesError::AlreadyExists(into.address.to_string()));
                }

                into
            }

            None => self.spot(destination)?,
        }
        .writable(read_only)?
        .fit_for_something_new()?;

        let action = if from.leads_to_a_folder(&stat) {
            Action::MoveFolder
        } else {
            Action::MoveFile
        };

        if !self.moved_in_place(&from, &into)? {
            let copied = self.copied(&from, &stat, &into)?;
            let _unheld = self.unheld(&[&from, &into])?;

            copied
                .become_the(&into, self)
                .map_err(|error| refused(error, &into.address, source))?;

            self.remove(&from, kind(&stat))?;
        }

        Ok(self.changed(action, &into, Some(source.clone())))
    }

    pub fn copy_item(&self, source: &Address, destination: &Address) -> Result<Change, FilesError> {
        let read_only = |address: &Address| FilesError::DestinationReadOnly(address.root.clone());

        if self.root(&destination.root)?.access() == Access::ReadOnly {
            return Err(read_only(destination));
        }

        let from = self
            .find(source)?
            .ok_or_else(|| FilesError::Missing(source.to_string()))?;
        let folder = self.existing_folder(destination)?;

        if from.handle.is_folder() {
            if folder.is_some() {
                return Err(FilesError::AlreadyExists(destination.to_string()));
            }

            let into = self
                .spot(destination)?
                .writable(read_only)?
                .fit_for_something_new()?;

            return self.copy_folder(&from.handle, source, &into);
        }

        let into = match folder {
            Some(folder) => {
                let direct = self.inside(folder, destination, source)?;

                self.spot_behind_links(&direct.address)?
            }

            None => self.spot_behind_links(destination)?,
        }
        .writable(read_only)?
        .fit_for_something_new()?;

        self.copy_file(&from.handle, source, &into)
    }

    fn copy_file(
        &self,
        from: &Handle,
        source: &Address,
        into: &Spot,
    ) -> Result<Change, FilesError> {
        if into.holds(from.identity())? {
            return Err(FilesError::AlreadyExists(into.address.to_string()));
        }

        let action = match into.stat()? {
            Some(stat) if kind(&stat) == FileType::Directory => {
                return Err(FilesError::AlreadyExists(into.address.to_string()));
            }

            Some(_) => Action::ModifyFile,
            None => Action::CreateFile,
        };

        let copied = self.poured_beside(from, source, &into.folder)?;
        let _unheld = self.unheld(&[into])?;

        copied
            .become_the(into, self)
            .map_err(FilesError::at(into.address.to_string()))?;

        Ok(self.changed(action, into, None))
    }

    fn copy_folder(
        &self,
        from: &Handle,
        source: &Address,
        into: &Spot,
    ) -> Result<Change, FilesError> {
        if into.stat()?.is_some() {
            return Err(FilesError::AlreadyExists(into.address.to_string()));
        }

        let copied = self.folder_beside(from, source, &into.folder)?;

        copied
            .become_the(into, self)
            .map_err(|error| refused(error, &into.address, source))?;

        Ok(self.changed(Action::CreateFolder, into, None))
    }

    fn existing_folder(&self, address: &Address) -> Result<Option<Found>, FilesError> {
        Ok(self.find(address)?.filter(|found| found.handle.is_folder()))
    }

    fn inside(
        &self,
        folder: Found,
        address: &Address,
        source: &Address,
    ) -> Result<Spot, FilesError> {
        let name = source
            .path
            .name()
            .ok_or_else(|| FilesError::RootItself(source.root.clone()))?;

        self.spot_in(folder, &address.child(name), name)
    }

    fn moved_in_place(&self, from: &Spot, into: &Spot) -> Result<bool, FilesError> {
        let _unheld = self.unheld(&[from, into])?;

        let step = Step::Moved {
            from: from.real(),
            to: into.real(),
        };

        match self.as_ours(step, || into.take_over(&from.folder, &from.name)) {
            Ok(()) => {
                let _ = from.folder.sync();
                let _ = into.folder.sync();

                Ok(true)
            }

            Err(error) if error.kind() == io::ErrorKind::CrossesDevices => Ok(false),
            Err(error) => Err(refused(error, &into.address, &from.address)),
        }
    }

    fn copied(&self, from: &Spot, stat: &Stat, into: &Spot) -> Result<Scratch, FilesError> {
        let failed = || FilesError::at(from.address.to_string());

        if kind(stat) == FileType::Symlink {
            return readlinkat(&from.folder, &from.name, Vec::new())
                .map_err(io::Error::from)
                .and_then(|target| self.scratch_link(&into.folder, &target))
                .map_err(failed());
        }

        let handle = from.folder.open_below(&from.name).map_err(failed())?;

        if handle.real() != from.real() {
            return Err(FilesError::LeadsOut(from.address.to_string()));
        }

        if handle.is_folder() {
            self.folder_beside(&handle, &from.address, &into.folder)
        } else {
            self.poured_beside(&handle, &from.address, &into.folder)
        }
    }

    fn poured_beside(
        &self,
        from: &Handle,
        source: &Address,
        folder: &Handle,
    ) -> Result<Scratch, FilesError> {
        let failed = || FilesError::at(source.to_string());

        let (scratch, into) = self.scratch_file(folder).map_err(failed())?;

        self.pour_file(from, &into, folder, source)?;
        into.sync_all().map_err(failed())?;

        Ok(scratch)
    }

    fn folder_beside(
        &self,
        from: &Handle,
        source: &Address,
        folder: &Handle,
    ) -> Result<Scratch, FilesError> {
        let failed = || FilesError::at(source.to_string());

        if folder.real().starts_with(from.real()) {
            return Err(FilesError::IntoItself(source.to_string()));
        }

        self.has_reserved_below(from.real())?;

        let (scratch, top) = self.scratch_folder(folder).map_err(failed())?;
        let mut waiting = vec![PathBuf::new()];

        while let Some(below) = waiting.pop() {
            let there = open_within(from, &below, source)?;
            let here = open_within(&top, &below, source)?;

            for name in there.names().map_err(failed())? {
                let Some(stat) = there.stat_of(&name).map_err(failed())? else {
                    continue;
                };

                if is_scratch(&name) {
                    continue;
                }

                match kind(&stat) {
                    FileType::Directory => {
                        mkdirat(&here, &name, FOR_EVERYONE)
                            .map_err(io::Error::from)
                            .map_err(failed())?;
                        waiting.push(below.join(name));
                    }

                    FileType::Symlink => {
                        readlinkat(&there, &name, Vec::new())
                            .and_then(|target| symlinkat(target, &here, &name))
                            .map_err(io::Error::from)
                            .map_err(failed())?;
                    }

                    FileType::RegularFile => {
                        let file = open_within(&there, Path::new(&name), source)?;
                        let into = here.create(&name).map_err(failed())?;

                        self.pour_file(&file, &into, folder, source)?;
                    }

                    _ => return Err(FilesError::NotAFile(below.join(name).display().to_string())),
                }
            }
        }

        top.sync_the_disk().map_err(failed())?;

        Ok(scratch)
    }

    fn pour_file(
        &self,
        from: &Handle,
        mut into: &File,
        disk: &Handle,
        source: &Address,
    ) -> Result<(), FilesError> {
        let failed = || FilesError::at(source.to_string());

        if !from.is_file() {
            return Err(FilesError::NotAFile(source.to_string()));
        }

        let size = u64::try_from(from.stat().st_size).unwrap_or_default();
        let opened = from.read().map_err(failed())?;

        self.pour(&opened, size, &mut into, Some(disk), &source.to_string())?;

        opened
            .metadata()
            .and_then(|metadata| like_the_original(into, &metadata))
            .map_err(failed())
    }
}

fn like_the_original(copy: &File, original: &Metadata) -> io::Result<()> {
    let mode = original.permissions().mode() & ALL_PERMISSIONS;
    let times = FileTimes::new()
        .set_accessed(original.accessed()?)
        .set_modified(original.modified()?);

    copy.set_permissions(Permissions::from_mode(mode))?;
    copy.set_times(times)
}

fn open_within(top: &Handle, below: &Path, source: &Address) -> Result<Handle, FilesError> {
    let opened = top
        .open_below(below)
        .map_err(FilesError::at(source.to_string()))?;

    if opened.real() == top.real().join(below) {
        Ok(opened)
    } else {
        Err(FilesError::LeadsOut(source.to_string()))
    }
}

fn refused(error: io::Error, destination: &Address, source: &Address) -> FilesError {
    match error.kind() {
        io::ErrorKind::InvalidInput => FilesError::IntoItself(source.to_string()),

        io::ErrorKind::NotADirectory
        | io::ErrorKind::IsADirectory
        | io::ErrorKind::DirectoryNotEmpty
        | io::ErrorKind::AlreadyExists => FilesError::AlreadyExists(destination.to_string()),

        _ => FilesError::at(destination.to_string())(error),
    }
}
