use redb::{ReadableDatabase as _, ReadableTable as _};

use crate::{Store, StoreError, schema::LAST_PRINT};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownProcess {
    pub id: u32,
    pub started: u64,
    pub boot: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LastPrint {
    pub file: Option<String>,
    pub klipper: Option<KnownProcess>,
    pub out_of_reach_since: Option<f64>,
}

pub(crate) type LastPrintRow = (
    Option<&'static str>,
    Option<(u32, u64, &'static str)>,
    Option<f64>,
);

impl Store {
    pub fn last_print(&self) -> Result<Option<LastPrint>, StoreError> {
        let table = self.database.begin_read()?.open_table(LAST_PRINT)?;

        Ok(table.get(())?.map(|row| {
            let (file, klipper, out_of_reach_since) = row.value();

            LastPrint {
                file: file.map(str::to_owned),
                klipper: klipper.map(|(id, started, boot)| KnownProcess {
                    id,
                    started,
                    boot: boot.to_owned(),
                }),
                out_of_reach_since,
            }
        }))
    }

    pub fn keep_last_print(&self, print: Option<&LastPrint>) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        match print {
            None => {
                write.open_table(LAST_PRINT)?.remove(())?;
            }

            Some(print) => {
                let klipper = print
                    .klipper
                    .as_ref()
                    .map(|process| (process.id, process.started, process.boot.as_str()));

                write.open_table(LAST_PRINT)?.insert(
                    (),
                    (print.file.as_deref(), klipper, print.out_of_reach_since),
                )?;
            }
        }

        write.commit()?;

        Ok(())
    }
}
