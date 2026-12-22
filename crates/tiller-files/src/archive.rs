use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::File,
    io::{self, BufWriter},
    time::SystemTime,
};

use jiff::{Timestamp, tz::TimeZone};
use rustix::fs::{FileType, Stat};
use zip::{CompressionMethod, DateTime, ZipWriter, result::ZipError, write::SimpleFileOptions};

use crate::{
    Access, Action, Address, Change, Files, FilesError,
    files::Found,
    handle::{Handle, Identity, kind},
};

const NEEDS_ZIP64: u64 = 0xf000_0000;
const READABLE_BY_EVERYONE: u32 = 0o644;

struct Archive<'a> {
    files: &'a Files,
    disk: &'a Handle,
    writer: ZipWriter<BufWriter<File>>,
    compression: CompressionMethod,
    packed: HashSet<Identity>,
}

pub fn default_archive_name(at: SystemTime) -> String {
    let moment = Timestamp::try_from(at)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system());

    format!("collection-{}.zip", moment.strftime("%Y%m%d-%H%M%S"))
}

impl Files {
    pub fn archive(
        &self,
        items: &[Address],
        destination: &Address,
        store_only: bool,
    ) -> Result<Change, FilesError> {
        let read_only = |address: &Address| FilesError::DestinationReadOnly(address.root.clone());

        if self.root(&destination.root)?.access() == Access::ReadOnly {
            return Err(read_only(destination));
        }

        if items.is_empty() {
            return Err(FilesError::NothingToArchive);
        }

        let into = self
            .spot_behind_links(destination)?
            .writable(read_only)?
            .fit_for_something_new()?;

        let replaced = into.stat()?;

        if replaced.is_some_and(|stat| kind(&stat) == FileType::Directory) {
            return Err(FilesError::AlreadyExists(destination.to_string()));
        }

        let (scratch, file) = self
            .scratch_file(&into.folder)
            .map_err(FilesError::at(destination.to_string()))?;

        let mut archive = Archive {
            files: self,
            disk: &into.folder,
            writer: ZipWriter::new(BufWriter::new(file)),
            compression: if store_only {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            },
            packed: replaced.iter().map(Identity::of).collect(),
        };

        for item in items {
            archive.pack(item)?;
        }

        archive
            .finish()
            .map_err(FilesError::at(destination.to_string()))?;

        let _unheld = self.unheld(&[&into])?;

        scratch
            .become_the(&into, self)
            .map_err(FilesError::at(destination.to_string()))?;

        Ok(self.changed(Action::CreateFile, &into, None))
    }
}

impl Archive<'_> {
    fn pack(&mut self, item: &Address) -> Result<(), FilesError> {
        let Found { handle, .. } = self
            .files
            .find(item)?
            .ok_or_else(|| FilesError::Missing(item.to_string()))?;

        if handle.is_file() {
            return self.pack_file(item, &handle);
        }

        self.files.walk(item, |address, folder, seen| {
            if !seen.is_open {
                return Ok(());
            }

            match folder.open_below(OsStr::new(&seen.name)) {
                Ok(handle) if handle.identity() == seen.identity => {
                    match self.pack_file(&address, &handle) {
                        Err(FilesError::NotPermitted(_)) => Ok(()),
                        packed => packed,
                    }
                }

                _ => Ok(()),
            }
        })
    }

    fn pack_file(&mut self, address: &Address, handle: &Handle) -> Result<(), FilesError> {
        if !handle.is_file() {
            return Err(FilesError::NotAFile(address.to_string()));
        }

        if !self.packed.insert(handle.identity()) {
            return Ok(());
        }

        let name = address.to_string();
        let file = handle.read().map_err(FilesError::at(&name))?;
        let size = u64::try_from(handle.stat().st_size).unwrap_or_default();

        let options = SimpleFileOptions::default()
            .compression_method(self.compression)
            .large_file(size >= NEEDS_ZIP64)
            .unix_permissions(READABLE_BY_EVERYONE)
            .last_modified_time(wall_clock(handle.stat()));

        self.writer
            .start_file(&*name, options)
            .map_err(|error| match error {
                ZipError::Io(error) => FilesError::at(&name)(error),
                error => FilesError::Archive(error),
            })?;

        self.files
            .pour(&file, size, &mut self.writer, self.disk, &name)
    }

    fn finish(self) -> io::Result<()> {
        self.writer
            .finish()?
            .into_inner()
            .map_err(io::IntoInnerError::into_error)?
            .sync_all()
    }
}

fn wall_clock(stat: &Stat) -> DateTime {
    Timestamp::from_second(stat.st_mtime)
        .ok()
        .map(|moment| moment.to_zoned_datetime(TimeZone::system()).datetime())
        .and_then(|moment| DateTime::try_from(moment).ok())
        .unwrap_or_default()
}
