use std::collections::BTreeSet;

use redb::{ReadableDatabase as _, ReadableTable as _};

use crate::{
    Store, StoreError,
    schema::{GCODE_CHECKS, GCODE_FILES},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GcodeStamp {
    pub reader: u32,
    pub size: u64,
    pub modified: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GcodeFile {
    pub stamp: GcodeStamp,
    pub uuid: u128,
    pub json: Vec<u8>,
}

pub(crate) type GcodeRow = (u32, u64, f64, u128, &'static [u8]);

pub(crate) fn read(
    (reader, size, modified, uuid, json): (u32, u64, f64, u128, &[u8]),
) -> GcodeFile {
    GcodeFile {
        stamp: GcodeStamp {
            reader,
            size,
            modified,
        },
        uuid,
        json: json.to_owned(),
    }
}

impl Store {
    pub fn gcode_files<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<Option<GcodeFile>>, StoreError> {
        let files = self.database.begin_read()?.open_table(GCODE_FILES)?;

        paths
            .into_iter()
            .map(|path| Ok(files.get(path)?.map(|row| read(row.value()))))
            .collect()
    }

    pub fn gcode_files_at_or_below(
        &self,
        path: &str,
    ) -> Result<Vec<(String, GcodeFile)>, StoreError> {
        let files = self.database.begin_read()?.open_table(GCODE_FILES)?;
        let inside = format!("{path}/");
        let right_after = format!("{path}0");

        let itself = files
            .get(path)?
            .map(|row| (path.to_owned(), read(row.value())));
        let below = files
            .range(inside.as_str()..right_after.as_str())?
            .map(|row| {
                let (path, file) = row?;

                Ok((path.value().to_owned(), read(file.value())))
            });

        itself.into_iter().map(Ok).chain(below).collect()
    }

    pub fn gcode_stamps(&self) -> Result<Vec<(String, GcodeStamp)>, StoreError> {
        let files = self.database.begin_read()?.open_table(GCODE_FILES)?;

        files
            .iter()?
            .map(|row| {
                let (path, file) = row?;
                let (reader, size, modified, ..) = file.value();

                Ok((
                    path.value().to_owned(),
                    GcodeStamp {
                        reader,
                        size,
                        modified,
                    },
                ))
            })
            .collect()
    }

    pub fn keep_gcode_files(
        &self,
        changes: &[(String, Option<GcodeFile>)],
    ) -> Result<(), StoreError> {
        if changes.is_empty() {
            return Ok(());
        }

        let write = self.database.begin_write()?;

        {
            let mut files = write.open_table(GCODE_FILES)?;
            let mut checks = write.open_table(GCODE_CHECKS)?;

            let mut replaced = BTreeSet::new();
            let mut kept = BTreeSet::new();

            for (path, file) in changes {
                let Some(GcodeFile { stamp, uuid, json }) = file else {
                    replaced.extend(files.remove(path.as_str())?.map(|row| row.value().3));
                    continue;
                };

                if json.len() > self.bounds.record_bytes {
                    return Err(StoreError::RecordTooLarge {
                        record: path.clone(),
                        limit: self.bounds.record_bytes,
                    });
                }

                let row = (
                    stamp.reader,
                    stamp.size,
                    stamp.modified,
                    *uuid,
                    json.as_slice(),
                );

                replaced.extend(files.insert(path.as_str(), row)?.map(|row| row.value().3));
                kept.insert(*uuid);
            }

            for gone in replaced.difference(&kept) {
                checks.remove(gone)?;
            }
        }

        write.commit()?;

        Ok(())
    }
}
