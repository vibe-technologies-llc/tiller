use std::io::{self, Read};

use rustix::fs::AtFlags;
use serde::{Deserialize, Serialize};
use tiller_gcode::{ImageFormat, Thumbnail};

use crate::{
    Access, Address, Files, FilesError, RelativePath,
    change::make_folder,
    handle::Handle,
    listing::{GCODE_EXTENSIONS, GCODE_ROOT},
    scratch::Scratch,
};

pub const PICTURE_FOLDER: &str = ".thumbs";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub size: u64,
    pub format: ImageFormat,
}

impl Picture {
    pub fn name_for(&self, gcode: &RelativePath) -> Option<String> {
        Some(format!(
            "{PICTURE_FOLDER}/{}-{}x{}.{}",
            gcode.as_path().file_stem()?.to_str()?,
            self.width,
            self.height,
            self.format.extension()
        ))
    }

    pub fn path_for(&self, gcode: &RelativePath) -> Option<RelativePath> {
        let beside = RelativePath::parse(&self.name_for(gcode)?).ok()?;

        Some(gcode.parent()?.join(&beside))
    }

    fn has_the_name_of(&self, other: &Self) -> bool {
        (self.width, self.height, self.format) == (other.width, other.height, other.format)
    }
}

#[derive(Debug)]
pub(crate) struct StagedPicture {
    picture: Picture,
    scratch: Scratch,
}

#[derive(Debug, Default)]
pub(crate) struct Staged {
    pub pictures: Vec<StagedPicture>,
    pub kept_out: Vec<Picture>,
}

impl Files {
    pub(crate) fn stage_pictures(&self, gcode: &RelativePath, images: &[Thumbnail]) -> Staged {
        let mut staged = Staged::default();

        for Thumbnail {
            format,
            width,
            height,
            bytes,
        } in images
        {
            let picture = Picture {
                width: *width,
                height: *height,
                size: bytes.len() as u64,
                format: *format,
            };

            let is_there = staged
                .pictures
                .iter()
                .map(|other| &other.picture)
                .chain(&staged.kept_out)
                .any(|other| other.has_the_name_of(&picture));

            if is_there || picture.path_for(gcode).is_none() {
                continue;
            }

            let once_more_if_its_folder_was_just_removed =
                || self.stage(gcode, picture.size, bytes.as_slice());

            match self
                .stage(gcode, picture.size, bytes.as_slice())
                .or_else(|_| once_more_if_its_folder_was_just_removed())
            {
                Ok(scratch) => staged.pictures.push(StagedPicture { picture, scratch }),
                Err(FilesError::NoRoom) => staged.kept_out.push(picture),
                Err(_) => {}
            }
        }

        staged
    }

    pub fn refuse_unless_pictures_fit(
        &self,
        gcode: &RelativePath,
        pictures: &[Picture],
    ) -> Result<(), FilesError> {
        let folder = gcode
            .parent()
            .ok_or_else(|| FilesError::NotAFile(gcode.to_string()))?;
        let beside = self.folder(&Address::new(GCODE_ROOT, folder))?;

        let together = pictures
            .iter()
            .fold(0_u64, |sum, picture| sum.saturating_add(picture.size));

        self.room_for(together, &beside.handle)?;

        let _all_at_once = pictures
            .iter()
            .map(|picture| self.stage(gcode, picture.size, io::repeat(0).take(picture.size)))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(())
    }

    fn stage(
        &self,
        gcode: &RelativePath,
        size: u64,
        mut contents: impl Read,
    ) -> Result<Scratch, FilesError> {
        let failed = || FilesError::at(gcode.to_string());

        let folder = self.picture_folder_made_for(gcode)?;

        self.room_for(size, &folder)?;

        let (scratch, mut file) = self.scratch_file(&folder).map_err(failed())?;

        io::copy(&mut contents, &mut file)
            .and_then(|_| file.sync_all())
            .map_err(failed())?;

        Ok(scratch)
    }

    pub(crate) fn settle_pictures(
        gcode: &RelativePath,
        staged: Vec<StagedPicture>,
    ) -> Vec<Picture> {
        let mut settled = Vec::new();

        for StagedPicture { picture, scratch } in staged {
            let name = picture.path_for(gcode);
            let name = name.as_ref().and_then(RelativePath::name);

            if name.is_some_and(|name| scratch.take_the_name(name.as_ref()).is_ok()) {
                settled.push(picture);
            }
        }

        settled
    }

    pub fn remove_pictures(&self, gcode: &RelativePath, pictures: &[Picture]) {
        if pictures.is_empty() || self.has_a_twin(gcode) {
            return;
        }

        let Some(folder) = self.picture_folder_of(gcode) else {
            return;
        };

        for path in pictures
            .iter()
            .filter_map(|picture| picture.path_for(gcode))
        {
            if let Some(name) = path.name() {
                let _ = folder.unlink(name, AtFlags::empty());
            }
        }

        self.remove_picture_folder_if_empty(gcode);
    }

    pub fn move_pictures(
        &self,
        from: &RelativePath,
        to: &RelativePath,
        pictures: &[Picture],
    ) -> bool {
        if pictures.is_empty() {
            return true;
        }

        if self.has_a_twin(from) {
            return false;
        }

        let Some((source, target)) = self
            .picture_folder_of(from)
            .zip(self.picture_folder_made_for(to).ok())
        else {
            return false;
        };

        let are_moved = pictures.iter().all(|picture| {
            let paths = picture.path_for(from).zip(picture.path_for(to));

            paths
                .as_ref()
                .and_then(|(from, to)| from.name().zip(to.name()))
                .is_some_and(|(old, new)| source.rename(old, &target, new).is_ok())
        });

        self.remove_picture_folder_if_empty(from);

        are_moved
    }

    fn picture_folder_of(&self, gcode: &RelativePath) -> Option<Handle> {
        self.folder(&address_of_pictures(gcode)?)
            .ok()
            .filter(|found| found.access == Access::ReadWrite)
            .map(|found| found.handle)
    }

    fn picture_folder_made_for(&self, gcode: &RelativePath) -> Result<Handle, FilesError> {
        let address =
            address_of_pictures(gcode).ok_or_else(|| FilesError::NotAFile(gcode.to_string()))?;

        if self.find(&address)?.is_none() {
            let spot = self
                .spot(&address)?
                .writable(|_| FilesError::FolderReadOnly)?;

            match make_folder(&spot) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                    return Err(FilesError::at(address.to_string())(error));
                }

                _ => {}
            }
        }

        self.picture_folder_of(gcode)
            .ok_or(FilesError::FolderReadOnly)
    }

    fn remove_picture_folder_if_empty(&self, gcode: &RelativePath) {
        let spot = address_of_pictures(gcode).and_then(|address| self.spot(&address).ok());

        if let Some(spot) = spot {
            let _ = spot.unlink(AtFlags::REMOVEDIR);
        }
    }

    fn has_a_twin(&self, gcode: &RelativePath) -> bool {
        GCODE_EXTENSIONS
            .iter()
            .map(|extension| gcode.with_extension(extension))
            .filter(|twin| twin != gcode)
            .any(|twin| {
                self.find(&Address::new(GCODE_ROOT, twin))
                    .is_ok_and(|found| found.is_some())
            })
    }
}

fn address_of_pictures(gcode: &RelativePath) -> Option<Address> {
    Some(Address::new(
        GCODE_ROOT,
        gcode.parent()?.child(PICTURE_FOLDER),
    ))
}
