use std::collections::BTreeMap;

use redb::{ReadableDatabase as _, ReadableTable as _};
use serde::{Deserialize, Serialize};

use crate::{Store, StoreError, schema::SPOOL_USE};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct SpoolUse {
    pub active: Option<i64>,
    pub owed: Vec<OwedLength>,
    pub followed: Option<FollowedExtruders>,
    pub sent: Option<SentLength>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct OwedLength {
    pub spool: i64,
    pub length: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FollowedExtruders {
    pub spool: Option<i64>,
    pub furthest: BTreeMap<String, f64>,
    pub print: Option<FollowedPrint>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FollowedPrint {
    pub file: String,
    pub start_by_klippers_clock: f64,
    pub total_duration: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct SentLength {
    pub spool: i64,
    pub used_before: f64,
    pub at_most: Option<f64>,
}

impl Store {
    pub fn spool_use(&self) -> Result<SpoolUse, StoreError> {
        let table = self.database.begin_read()?.open_table(SPOOL_USE)?;

        match table.get(())? {
            Some(kept) => Ok(serde_json::from_slice(kept.value())?),
            None => Ok(SpoolUse::default()),
        }
    }

    pub fn keep_spool_use(&self, spool_use: &SpoolUse) -> Result<(), StoreError> {
        let row = serde_json::to_vec(spool_use)?;
        let write = self.database.begin_write()?;

        write.open_table(SPOOL_USE)?.insert((), row.as_slice())?;
        write.commit()?;

        Ok(())
    }
}
