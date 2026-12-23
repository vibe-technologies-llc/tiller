use redb::{ReadableDatabase as _, ReadableTable as _};
use serde::{Deserialize, Serialize};

use crate::{Store, StoreError, schema::JOB_QUEUE};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct QueuedJob {
    pub id: String,
    pub file: String,
    pub size: u64,
    pub modified: f64,
    pub user: Option<String>,
    pub added: f64,
}

impl Store {
    pub fn job_queue(&self) -> Result<Vec<QueuedJob>, StoreError> {
        let table = self.database.begin_read()?.open_table(JOB_QUEUE)?;

        match table.get(())? {
            Some(jobs) => Ok(serde_json::from_slice(jobs.value())?),
            None => Ok(Vec::new()),
        }
    }

    pub fn keep_job_queue(&self, jobs: &[QueuedJob]) -> Result<(), StoreError> {
        let row = serde_json::to_vec(jobs)?;
        let write = self.database.begin_write()?;

        write.open_table(JOB_QUEUE)?.insert((), row.as_slice())?;
        write.commit()?;

        Ok(())
    }
}
