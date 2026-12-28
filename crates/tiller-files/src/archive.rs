use std::{
    collections::HashSet,
    ffi::OsStr,
    io::{self, BufWriter, Seek, Write},
    time::SystemTime,
};

use jiff::{Timestamp, tz::TimeZone};
use rustix::fs::{FileType, Stat};
use zip::{CompressionMethod, DateTime, ZipWriter, result::ZipError, write::SimpleFileOptions};

use crate::{
    Access, Action, Address, Change, Files, FilesError,
    files::Found,
    handle::{Handle, Identity, kind},
    severable::Severable,
};

const NEEDS_ZIP64: u64 = 0xf000_0000;
const READABLE_BY_EVERYONE: u32 = 0o644;
const FASTEST_THAT_STILL_SHRINKS: i64 = 1;

const COMPRESSED_ALREADY: [&str; 17] = [
    "3mf", "7z", "avi", "bz2", "gif", "gz", "jpeg", "jpg", "mkv", "mp4", "png", "ufp", "webm",
    "webp", "xz", "zip", "zst",
];

#[derive(Clone, Copy)]
enum Compression {
    Stored,
    Deflated,
    Fast,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gaps {
    Allowed,
    Refused,
}

struct Archive<'a, W: Write + Seek> {
    files: &'a Files,
    disk: Option<&'a Handle>,
    writer: ZipWriter<W>,
    compression: Compression,
    gaps: Gaps,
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
            disk: Some(&into.folder),
            writer: ZipWriter::new(BufWriter::new(file)),
            compression: if store_only {
                Compression::Stored
            } else {
                Compression::Deflated
            },
            gaps: Gaps::Allowed,
            packed: replaced.iter().map(Identity::of).collect(),
        };

        archive.pack_all(items)?;

        archive
            .finish()
            .and_then(|writer| writer.into_inner().map_err(io::IntoInnerError::into_error))
            .and_then(|file| file.sync_all())
            .map_err(FilesError::at(destination.to_string()))?;

        let _unheld = self.unheld(&[&into])?;

        scratch
            .become_the(&into, self)
            .map_err(FilesError::at(destination.to_string()))?;

        Ok(self.changed(Action::CreateFile, &into, None))
    }

    pub fn check_selection(&self, items: &[Address]) -> Result<(), FilesError> {
        if items.is_empty() {
            return Err(FilesError::NothingToArchive);
        }

        for item in items {
            let Found { handle, .. } = self
                .find(item)?
                .ok_or_else(|| FilesError::Missing(item.to_string()))?;

            if handle.is_file() {
                handle.read().map_err(FilesError::at(item.to_string()))?;
            } else {
                self.folder(item)?
                    .handle
                    .names()
                    .map_err(FilesError::at(item.to_string()))?;
            }
        }

        Ok(())
    }

    pub fn stream_archive(&self, items: &[Address], into: impl Write) -> Result<(), FilesError> {
        if items.is_empty() {
            return Err(FilesError::NothingToArchive);
        }

        let (into, cut) = Severable::new(into);
        let mut archive = Archive {
            files: self,
            disk: None,
            writer: ZipWriter::new_stream(into),
            compression: Compression::Fast,
            gaps: Gaps::Refused,
            packed: HashSet::new(),
        };
        let _nothing_more_reaches_it_once_we_leave = cut;

        archive.pack_all(items)?;

        archive
            .finish()
            .and_then(|writer| writer.into_inner().flush())
            .map_err(FilesError::at("the download"))
    }
}

impl<W: Write + Seek> Archive<'_, W> {
    fn pack_all(&mut self, items: &[Address]) -> Result<(), FilesError> {
        items.iter().try_for_each(|item| self.pack(item))
    }

    fn pack(&mut self, item: &Address) -> Result<(), FilesError> {
        let Found { handle, .. } = self
            .files
            .find(item)?
            .ok_or_else(|| FilesError::Missing(item.to_string()))?;

        if handle.is_file() {
            return self.pack_file(item, &handle);
        }

        let files = self.files;
        let gaps = self.gaps;
        let gone = move |address: &Address| match gaps {
            Gaps::Allowed => Ok(()),
            Gaps::Refused => Err(FilesError::ChangedMeanwhile(address.to_string())),
        };

        files.walk_telling_of_the_lost(item, gone, |address, folder, seen| {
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

                _ => gone(&address),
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

        let options = self
            .compression
            .of(address)
            .large_file(size >= NEEDS_ZIP64)
            .unix_permissions(READABLE_BY_EVERYONE)
            .last_modified_time(wall_clock(handle.stat()));

        self.writer
            .start_file(&*name, options)
            .map_err(|error| match error {
                ZipError::Io(error) => FilesError::at(&name)(error),
                error => FilesError::Archive(error),
            })?;

        let poured = self
            .files
            .pour(&file, size, &mut self.writer, self.disk, &name)?;

        if poured < size && self.gaps == Gaps::Refused {
            return Err(FilesError::ChangedMeanwhile(name));
        }

        Ok(())
    }

    fn finish(self) -> io::Result<W> {
        Ok(self.writer.finish()?)
    }
}

impl Compression {
    fn of(self, address: &Address) -> SimpleFileOptions {
        let options = SimpleFileOptions::default();
        let stored = options.compression_method(CompressionMethod::Stored);
        let deflated = options.compression_method(CompressionMethod::Deflated);

        match self {
            Self::Stored => stored,
            Self::Deflated => deflated,
            Self::Fast if is_compressed_already(address) => stored,
            Self::Fast => deflated.compression_level(Some(FASTEST_THAT_STILL_SHRINKS)),
        }
    }
}

fn is_compressed_already(address: &Address) -> bool {
    address
        .path
        .as_path()
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| {
            COMPRESSED_ALREADY
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

fn wall_clock(stat: &Stat) -> DateTime {
    Timestamp::from_second(stat.st_mtime)
        .ok()
        .map(|moment| moment.to_zoned_datetime(TimeZone::system()).datetime())
        .and_then(|moment| DateTime::try_from(moment).ok())
        .unwrap_or_default()
}
