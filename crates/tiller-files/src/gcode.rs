use std::fs::File;

use tiller_gcode::{GcodeError, Metadata, miniature_of, read_metadata};

use crate::{
    Address, Files, FilesError, Picture, RelativePath,
    listing::{GCODE_ROOT, is_readable_gcode},
    picture::{Staged, StagedPicture},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FileVersion {
    pub size: u64,
    pub modified: f64,
}

#[derive(Debug)]
pub struct GcodeReading {
    pub version: FileVersion,
    pub metadata: Metadata,
    pub kept_out: Vec<Picture>,
    path: RelativePath,
    pictures: Vec<StagedPicture>,
}

impl GcodeReading {
    pub fn keep_pictures(&mut self) -> Vec<Picture> {
        Files::settle_pictures(&self.path, std::mem::take(&mut self.pictures))
    }
}

impl Files {
    pub fn gcode_version(&self, path: &RelativePath) -> Result<Option<FileVersion>, FilesError> {
        if !is_readable_gcode(path) {
            return Ok(None);
        }

        let found = self.find(&Address::new(GCODE_ROOT, path.clone()))?;

        Ok(found
            .filter(|found| found.handle.is_file())
            .map(|found| found.info())
            .filter(|info| info.size > 0)
            .map(|info| FileVersion {
                size: info.size,
                modified: info.modified,
            }))
    }

    pub fn open_gcode(
        &self,
        path: &RelativePath,
    ) -> Result<Option<(FileVersion, File)>, FilesError> {
        if !is_readable_gcode(path) {
            return Ok(None);
        }

        let address = Address::new(GCODE_ROOT, path.clone());
        let found = self
            .find(&address)?
            .filter(|found| found.handle.is_file() && found.info().size > 0);

        let Some(found) = found else {
            return Ok(None);
        };

        let info = found.info();
        let version = FileVersion {
            size: info.size,
            modified: info.modified,
        };
        let file = found
            .handle
            .read()
            .map_err(FilesError::at(address.to_string()))?;

        Ok(Some((version, file)))
    }

    pub fn read_gcode(&self, path: &RelativePath) -> Result<Option<GcodeReading>, FilesError> {
        let Some(version) = self.gcode_version(path)? else {
            return Ok(None);
        };

        let address = Address::new(GCODE_ROOT, path.clone());
        let failed = || FilesError::at(address.to_string());

        let Some(found) = self.find(&address)? else {
            return Ok(None);
        };

        let summary = found.handle.read().map_err(failed()).and_then(|file| {
            read_metadata(file).map_err(|GcodeError::Read(error)| failed()(error))
        })?;

        let mut images = summary.thumbnails;

        if let Some(miniature) = miniature_of(&images) {
            images.insert(0, miniature);
        }

        let Staged { pictures, kept_out } = self.stage_pictures(path, &images);

        Ok(Some(GcodeReading {
            version,
            metadata: summary.metadata,
            kept_out,
            pictures,
            path: path.clone(),
        }))
    }
}
