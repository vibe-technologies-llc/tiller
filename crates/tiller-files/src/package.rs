use std::{
    cell::Cell,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    rc::Rc,
};

use tiller_gcode::{LARGEST_PICTURE_IN_COMMENTS, thumbnail_comments};
use zip::{ZipArchive, result::ZipError};

use crate::{Files, FilesError, draft::Draft, handle::Handle};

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
    left: Rc<Cell<u64>>,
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

struct Package<'a> {
    archive: ZipArchive<Rationed<'a>>,
    model: usize,
    unpacks_to_at_most: u64,
    picture: String,
}

impl Files {
    pub(crate) fn unpack(
        &self,
        package: &File,
        folder: &Handle,
        name: &str,
    ) -> Result<Draft, FilesError> {
        let Package {
            mut archive,
            model,
            unpacks_to_at_most,
            picture,
        } = self.package_in(package, name)?;

        self.room_for(unpacks_to_at_most, folder)?;

        let mut model = archive.by_index(model).map_err(unreadable(name))?;
        let mut unpacked = self.draft(folder, name)?;
        let mut portion = vec![0; PORTION];

        self.add_to(&mut unpacked, picture.as_bytes(), name)?;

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

            self.add_to(&mut unpacked, &portion[..read], name)?;
        }
    }

    pub(crate) fn refuse_unless_it_fits_unpacked(
        &self,
        package: &File,
        folder: &Handle,
        name: &str,
    ) -> Result<(), FilesError> {
        self.room_for(self.package_in(package, name)?.unpacks_to_at_most, folder)
    }

    fn package_in<'a>(&self, file: &'a File, name: &str) -> Result<Package<'a>, FilesError> {
        let size = file.metadata().map_err(FilesError::at(name))?.len();
        let left = Rc::new(Cell::new(MOST_READ_OF_THE_INDEX));

        if has_a_large_index(file).map_err(FilesError::at(name))? {
            return Err(FilesError::PackageIndexTooLarge(name.to_owned()));
        }

        let mut archive = ZipArchive::new(Rationed {
            file,
            left: left.clone(),
        })
        .map_err(|error| {
            if left.get() == 0 {
                FilesError::PackageIndexTooLarge(name.to_owned())
            } else {
                unreadable(name)(error)
            }
        })?;

        left.set(u64::MAX);

        let picture = picture_in(&mut archive).unwrap_or_default();
        let model = index_of(&archive, MODEL)
            .ok_or_else(|| FilesError::PackageWithoutModel(name.to_owned()))?;
        let most_the_model_can_yield = archive.by_index(model).map_err(unreadable(name))?.size();

        let limit = size
            .saturating_mul(TIMES_ITS_SIZE_AT_MOST)
            .saturating_add(UNPACKED_WHATEVER_ITS_SIZE)
            .min(self.unpacked_at_most);

        if most_the_model_can_yield > limit {
            return Err(FilesError::PackageTooLarge {
                name: name.to_owned(),
                limit,
            });
        }

        Ok(Package {
            archive,
            model,
            unpacks_to_at_most: most_the_model_can_yield.saturating_add(picture.len() as u64),
            picture,
        })
    }
}

fn unreadable(name: &str) -> impl FnOnce(ZipError) -> FilesError {
    move |source| FilesError::PackageUnreadable {
        name: name.to_owned(),
        source,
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
