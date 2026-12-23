use std::{fs::File, io::Write as _};

use crate::{Files, FilesError, handle::Handle, scratch::Scratch};

pub(crate) struct Draft {
    pub scratch: Scratch,
    pub file: File,
    pub size: u64,
}

impl Files {
    pub(crate) fn draft(&self, folder: &Handle, name: &str) -> Result<Draft, FilesError> {
        let (scratch, file) = self.scratch_file(folder).map_err(FilesError::at(name))?;

        Ok(Draft {
            scratch,
            file,
            size: 0,
        })
    }

    pub(crate) fn add_to(
        &self,
        draft: &mut Draft,
        bytes: &[u8],
        name: &str,
    ) -> Result<(), FilesError> {
        self.room_for(bytes.len() as u64, draft.scratch.folder())?;
        draft.file.write_all(bytes).map_err(FilesError::at(name))?;
        draft.size += bytes.len() as u64;

        Ok(())
    }
}
