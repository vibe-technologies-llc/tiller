use std::path::PathBuf;

use redb::TransactionError;

use super::{FILE, Store, careful};
use crate::{Bounds, StoreError};

#[derive(Clone, Debug)]
pub struct StorePlace {
    folder: PathBuf,
    bounds: Bounds,
}

impl StorePlace {
    pub fn open_again(&self) -> Result<Store, StoreError> {
        let path = self.folder.join(FILE);
        let database = careful()
            .open(&path)
            .map_err(|source| StoreError::Open { path, source })?;

        Store::around(database, &self.folder, self.bounds)
    }
}

impl Store {
    pub fn place(&self) -> StorePlace {
        StorePlace {
            folder: self.folder.clone(),
            bounds: self.bounds,
        }
    }

    pub fn must_be_opened_again(&self) -> bool {
        matches!(
            self.database.try_begin_write(),
            Err(TransactionError::Storage(_))
        )
    }
}
