use redb::{ReadableDatabase as _, ReadableTable as _};

use crate::{Store, StoreError, schema::GCODE_CHECKS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcodeCheck {
    pub checker: u32,
    pub printer: u128,
    pub json: Vec<u8>,
}

pub(crate) type GcodeCheckRow = (u32, u128, &'static [u8]);

impl Store {
    pub fn gcode_check(&self, file: u128) -> Result<Option<GcodeCheck>, StoreError> {
        let checks = self.database.begin_read()?.open_table(GCODE_CHECKS)?;

        Ok(checks.get(file)?.map(|row| {
            let (checker, printer, json) = row.value();

            GcodeCheck {
                checker,
                printer,
                json: json.to_owned(),
            }
        }))
    }

    pub fn keep_gcode_check(&self, file: u128, check: &GcodeCheck) -> Result<(), StoreError> {
        let GcodeCheck {
            checker,
            printer,
            json,
        } = check;

        if json.len() > self.bounds.record_bytes {
            return Err(StoreError::RecordTooLarge {
                record: format!("the check of {file:x}"),
                limit: self.bounds.record_bytes,
            });
        }

        let write = self.database.begin_write()?;

        write
            .open_table(GCODE_CHECKS)?
            .insert(file, (*checker, *printer, json.as_slice()))?;
        write.commit()?;

        Ok(())
    }
}
