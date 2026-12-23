use std::{
    cell::Cell,
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write as _},
};

use tiller_gcode::{LARGEST_PICTURE_IN_COMMENTS, thumbnail_comments};
use zip::ZipArchive;

use crate::{Files, FilesError, handle::Handle, scratch::Scratch};

const MODEL: &str = "3D/model.gcode";
const PICTURE: &str = "Metadata/thumbnail.png";

const MOST_READ_OF_THE_INDEX: u64 = 1024 * 1024;
const TIMES_ITS_SIZE_AT_MOST: u64 = 100;
const UNPACKED_WHATEVER_ITS_SIZE: u64 = 16 * 1024 * 1024;
const PORTION: usize = 256 * 1024;

const END_OF_THE_INDEX: &[u8] = b"PK\x05\x06";
const MARK_OF_A_LARGE_INDEX: &[u8] = b"PK\x06\x07";
const LARGE_INDEX_MARK_LENGTH: usize = 20;
const LONGEST_END_OF_A_PACKAGE: u64 = 22 + 65_535 + 20;

struct Rationed<'a> {
    file: &'a File,
    left: &'a Cell<u64>,
}

impl Read for Rationed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self.left.get();

        if left == 0 && !buffer.is_empty() {
            return Err(io::ErrorKind::QuotaExceeded.into());
        }

        let most = usize::try_from(left).map_or(buffer.len(), |left| left.min(buffer.len()));
        let read = self.file.read(&mut buffer[..most])?;

        self.left.set(left - read as u64);

        Ok(read)
    }
}

impl Seek for Rationed<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.file.seek(to)
    }
}

pub(crate) struct Unpacked {
    pub scratch: Scratch,
    pub file: File,
    pub size: u64,
}

impl Files {
    pub(crate) fn unpack(
        &self,
        package: &File,
        folder: &Handle,
        name: &str,
    ) -> Result<Unpacked, FilesError> {
        let unreadable = |source| FilesError::PackageUnreadable {
            name: name.to_owned(),
            source,
        };

        let size = package.metadata().map_err(FilesError::at(name))?.len();
        let left = Cell::new(MOST_READ_OF_THE_INDEX);

        if has_a_large_index(package).map_err(FilesError::at(name))? {
            return Err(FilesError::PackageIndexTooLarge(name.to_owned()));
        }

        let mut archive = ZipArchive::new(Rationed {
            file: package,
            left: &left,
        })
        .map_err(|error| {
            if left.get() == 0 {
                FilesError::PackageIndexTooLarge(name.to_owned())
            } else {
                unreadable(error)
            }
        })?;

        left.set(u64::MAX);

        let picture = picture_in(&mut archive);
        let index = index_of(&archive, MODEL)
            .ok_or_else(|| FilesError::PackageWithoutModel(name.to_owned()))?;
        let mut model = archive.by_index(index).map_err(unreadable)?;

        let limit = size
            .saturating_mul(TIMES_ITS_SIZE_AT_MOST)
            .saturating_add(UNPACKED_WHATEVER_ITS_SIZE)
            .min(self.unpacked_at_most);
        let (scratch, file) = self.scratch_file(folder).map_err(FilesError::at(name))?;

        let mut unpacked = Unpacked {
            scratch,
            file,
            size: 0,
        };

        if let Some(comments) = picture {
            self.add_to(&mut unpacked, comments.as_bytes(), name)?;
        }

        let mut portion = vec![0; PORTION];
        let mut taken = 0;

        loop {
            let read = model
                .read(&mut portion)
                .map_err(|source| FilesError::PackageDamaged {
                    name: name.to_owned(),
                    source,
                })?;

            if read == 0 {
                return Ok(unpacked);
            }

            taken += read as u64;

            if taken > limit {
                return Err(FilesError::PackageTooLarge {
                    name: name.to_owned(),
                    limit,
                });
            }

            self.add_to(&mut unpacked, &portion[..read], name)?;
        }
    }

    fn add_to(&self, unpacked: &mut Unpacked, bytes: &[u8], name: &str) -> Result<(), FilesError> {
        self.room_for(bytes.len() as u64, unpacked.scratch.folder())?;
        unpacked
            .file
            .write_all(bytes)
            .map_err(FilesError::at(name))?;
        unpacked.size += bytes.len() as u64;

        Ok(())
    }
}

fn has_a_large_index(mut package: &File) -> io::Result<bool> {
    let size = package.seek(SeekFrom::End(0))?;
    let mut end = Vec::new();

    package.seek(SeekFrom::Start(
        size.saturating_sub(LONGEST_END_OF_A_PACKAGE),
    ))?;
    package.read_to_end(&mut end)?;

    Ok(end
        .windows(LARGE_INDEX_MARK_LENGTH + END_OF_THE_INDEX.len())
        .any(|window| {
            window.starts_with(MARK_OF_A_LARGE_INDEX) && window.ends_with(END_OF_THE_INDEX)
        }))
}

fn index_of<R: Read + Seek>(archive: &ZipArchive<R>, part: &str) -> Option<usize> {
    archive
        .index_for_name(&format!("/{part}"))
        .or_else(|| archive.index_for_name(part))
}

fn picture_in<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Option<String> {
    let index = index_of(archive, PICTURE)?;
    let mut png = Vec::new();

    archive
        .by_index(index)
        .ok()?
        .take(LARGEST_PICTURE_IN_COMMENTS as u64 + 1)
        .read_to_end(&mut png)
        .ok()?;

    thumbnail_comments(png)
}
