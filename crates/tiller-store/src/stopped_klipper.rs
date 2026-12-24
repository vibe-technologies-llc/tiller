use redb::{ReadableDatabase as _, ReadableTable as _};

use crate::{Store, StoreError, schema::STOPPED_KLIPPER};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedKlipper {
    pub unit: String,
    pub run: String,
    pub boot: String,
}

pub(crate) type StoppedKlipperRow = (&'static str, &'static str, &'static str);

impl Store {
    pub fn stopped_klipper(&self) -> Result<Option<StoppedKlipper>, StoreError> {
        let table = self.database.begin_read()?.open_table(STOPPED_KLIPPER)?;

        Ok(table.get(())?.map(|row| {
            let (unit, run, boot) = row.value();

            StoppedKlipper {
                unit: unit.to_owned(),
                run: run.to_owned(),
                boot: boot.to_owned(),
            }
        }))
    }

    pub fn keep_stopped_klipper(&self, klipper: &StoppedKlipper) -> Result<(), StoreError> {
        let StoppedKlipper { unit, run, boot } = klipper;
        let write = self.database.begin_write()?;

        write
            .open_table(STOPPED_KLIPPER)?
            .insert((), (unit.as_str(), run.as_str(), boot.as_str()))?;
        write.commit()?;

        Ok(())
    }

    pub fn forget_stopped_klipper(&self) -> Result<(), StoreError> {
        if self.stopped_klipper()?.is_none() {
            return Ok(());
        }

        let write = self.database.begin_write()?;

        write.open_table(STOPPED_KLIPPER)?.remove(())?;
        write.commit()?;

        Ok(())
    }
}
