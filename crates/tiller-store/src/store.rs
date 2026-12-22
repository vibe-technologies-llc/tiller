use std::path::Path;

use redb::{Database, ReadableDatabase, ReadableTable};
use serde_json::Value;

use crate::{
    StoreError,
    schema::{ABOUT, ITEMS, SCHEMA, SCHEMA_KEY},
};

#[derive(Debug)]
pub struct Store {
    database: Database,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let database = Database::create(path).map_err(|source| StoreError::Open {
            path: path.to_owned(),
            source,
        })?;
        let store = Self { database };

        store.settle_schema()?;

        Ok(store)
    }

    fn settle_schema(&self) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        {
            let mut about = write.open_table(ABOUT)?;

            let found = about.get(SCHEMA_KEY)?.map(|schema| schema.value());

            write.open_table(ITEMS)?;

            match found {
                Some(found) if found > SCHEMA => {
                    return Err(StoreError::NewerSchema {
                        found,
                        supported: SCHEMA,
                    });
                }

                Some(_) => {}

                None => {
                    about.insert(SCHEMA_KEY, SCHEMA)?;
                }
            }
        }

        write.commit()?;

        Ok(())
    }

    pub fn put(&self, namespace: &str, key: &str, value: &Value) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(value)?;
        let write = self.database.begin_write()?;

        write
            .open_table(ITEMS)?
            .insert((namespace, key), bytes.as_slice())?;
        write.commit()?;

        Ok(())
    }

    pub fn get(&self, namespace: &str, key: &str) -> Result<Option<Value>, StoreError> {
        let read = self.database.begin_read()?;
        let items = read.open_table(ITEMS)?;

        items
            .get((namespace, key))?
            .map(|bytes| serde_json::from_slice(bytes.value()).map_err(StoreError::from))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_was_put_is_there_after_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.redb");

        Store::open(&path)
            .unwrap()
            .put("tiller", "view", &json!({"theme": "Glacier"}))
            .unwrap();

        let store = Store::open(&path).unwrap();

        assert_eq!(
            store.get("tiller", "view").unwrap(),
            Some(json!({"theme": "Glacier"}))
        );
        assert_eq!(store.get("tiller", "other").unwrap(), None);
    }

    #[test]
    fn a_store_from_a_newer_tiller_is_refused_untouched() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.redb");
        let store = Store::open(&path).unwrap();

        let write = store.database.begin_write().unwrap();

        write
            .open_table(ABOUT)
            .unwrap()
            .insert(SCHEMA_KEY, SCHEMA + 1)
            .unwrap();
        write.commit().unwrap();
        drop(store);

        assert!(matches!(
            Store::open(&path),
            Err(StoreError::NewerSchema { found, .. }) if found == SCHEMA + 1
        ));
    }
}
