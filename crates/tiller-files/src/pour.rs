use std::{
    fs::File,
    io::{self, Read as _, Write},
};

use crate::{Files, FilesError, handle::Handle};

const BETWEEN_LOOKS_AT_THE_DISK: u64 = 16 * 1024 * 1024;

impl Files {
    pub(crate) fn pour(
        &self,
        from: &File,
        size: u64,
        into: &mut impl Write,
        disk: Option<&Handle>,
        path: &str,
    ) -> Result<u64, FilesError> {
        let mut left = size;

        while left > 0 {
            let portion = left.min(BETWEEN_LOOKS_AT_THE_DISK);

            if let Some(disk) = disk {
                self.room_for(portion, disk)?;
            }

            let poured = io::copy(&mut from.take(portion), into).map_err(FilesError::at(path))?;

            if poured == 0 {
                break;
            }

            left -= poured;
        }

        Ok(size - left)
    }
}
