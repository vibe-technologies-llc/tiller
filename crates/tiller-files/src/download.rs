use std::{
    fs::File,
    io,
    os::unix::fs::{FileExt as _, MetadataExt as _},
    time::SystemTime,
};

use crate::{Address, Files, FilesError, handle::Handle};

#[derive(Debug)]
pub struct Download {
    file: File,
    name: String,
    size: u64,
    modified: SystemTime,
    version: String,
}

impl Files {
    pub fn open_file(&self, address: &Address) -> Result<Download, FilesError> {
        let failed = || FilesError::at(address.to_string());

        let found = self
            .find(address)?
            .ok_or_else(|| FilesError::Missing(address.to_string()))?;

        if !found.handle.is_file() {
            return Err(FilesError::NotAFile(address.to_string()));
        }

        let name = address.path.name().unwrap_or_default().to_owned();

        Download::of(&found.handle, name).map_err(failed())
    }
}

impl Download {
    pub(crate) fn of(handle: &Handle, name: String) -> io::Result<Self> {
        let file = handle.read()?;
        let metadata = file.metadata()?;

        Ok(Self {
            name,
            size: metadata.len(),
            modified: metadata.modified()?,
            version: format!(
                "{:x}-{:x}-{:x}.{:x}",
                metadata.ino(),
                metadata.len(),
                metadata.mtime(),
                metadata.mtime_nsec()
            ),
            file,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn modified(&self) -> SystemTime {
        self.modified
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn read_at(&self, position: u64, length: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; length];

        self.file.read_exact_at(&mut bytes, position)?;

        Ok(bytes)
    }
}
