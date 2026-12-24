use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use crate::LinkError;

const NOT_WHOLE_YET: &str = ".part";

pub struct Landed {
    file: Option<File>,
    for_now: PathBuf,
    place: PathBuf,
    is_whole: bool,
}

impl Landed {
    pub fn begin(place: &Path) -> Result<Self, LinkError> {
        let mut name = place.as_os_str().to_owned();

        name.push(NOT_WHOLE_YET);

        let for_now = PathBuf::from(name);
        let file = File::create(&for_now).map_err(|source| not_written(place, source))?;

        Ok(Self {
            file: Some(file),
            for_now,
            place: place.to_owned(),
            is_whole: false,
        })
    }

    pub fn take(&mut self, piece: &[u8]) -> Result<(), LinkError> {
        let Some(file) = self.file.as_mut() else {
            return Err(not_written(
                &self.place,
                io::Error::from(io::ErrorKind::BrokenPipe),
            ));
        };

        file.write_all(piece)
            .map_err(|source| not_written(&self.place, source))
    }

    pub fn finish(mut self) -> Result<(), LinkError> {
        if let Some(file) = self.file.take() {
            file.sync_all()
                .map_err(|source| not_written(&self.place, source))?;
        }

        fs::rename(&self.for_now, &self.place)
            .map_err(|source| not_written(&self.place, source))?;
        self.is_whole = true;
        Ok(())
    }
}

impl Drop for Landed {
    fn drop(&mut self) {
        drop(self.file.take());

        if !self.is_whole {
            let _what_is_left_is_only_a_piece = fs::remove_file(&self.for_now);
        }
    }
}

fn not_written(place: &Path, source: io::Error) -> LinkError {
    LinkError::FileNotWritten {
        file: place.to_owned(),
        source,
    }
}
