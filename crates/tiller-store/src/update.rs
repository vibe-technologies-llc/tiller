use std::{collections::BTreeMap, path::PathBuf};

use redb::{ReadableDatabase as _, ReadableTable as _, TableDefinition};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    Store, StoreError,
    schema::{KNOWN_UPDATES, UNFINISHED_UPDATES},
};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct KnownUpdate {
    pub seen: Value,
    pub path: Option<PathBuf>,
    pub virtualenv: Option<PathBuf>,
    pub way_back: Option<WayBack>,
    pub trouble: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct WayBack {
    pub branch: String,
    pub commit: String,
    pub version: String,
    pub left_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStage {
    Moving,
    Packages,
    Restarting,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct UnfinishedUpdate {
    pub path: PathBuf,
    pub branch: String,
    pub from: String,
    pub to: String,
    pub version: String,
    pub virtualenv: Option<PathBuf>,
    pub requirements: Option<String>,
    pub services: Vec<String>,
    pub stage: UpdateStage,
}

impl KnownUpdate {
    pub fn read<T: DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_value(self.seen.clone()).ok()
    }
}

impl Store {
    pub fn known_updates(&self) -> Result<BTreeMap<String, KnownUpdate>, StoreError> {
        self.rows_by_name(KNOWN_UPDATES)
    }

    pub fn keep_known_update(&self, name: &str, known: &KnownUpdate) -> Result<(), StoreError> {
        self.keep_by_name(KNOWN_UPDATES, name, known)
    }

    pub fn unfinished_updates(&self) -> Result<BTreeMap<String, UnfinishedUpdate>, StoreError> {
        self.rows_by_name(UNFINISHED_UPDATES)
    }

    pub fn keep_unfinished_update(
        &self,
        name: &str,
        update: &UnfinishedUpdate,
    ) -> Result<(), StoreError> {
        self.keep_by_name(UNFINISHED_UPDATES, name, update)
    }

    pub fn settle_update(&self, name: &str, known: &KnownUpdate) -> Result<(), StoreError> {
        let row = serde_json::to_vec(known)?;
        let write = self.database.begin_write()?;

        write
            .open_table(KNOWN_UPDATES)?
            .insert(name, row.as_slice())?;
        write.open_table(UNFINISHED_UPDATES)?.remove(name)?;
        write.commit()?;

        Ok(())
    }

    fn rows_by_name<T: DeserializeOwned>(
        &self,
        table: TableDefinition<&str, &[u8]>,
    ) -> Result<BTreeMap<String, T>, StoreError> {
        let table = self.database.begin_read()?.open_table(table)?;

        let mut rows = BTreeMap::new();

        for entry in table.iter()? {
            let (name, row) = entry?;

            rows.insert(
                name.value().to_owned(),
                serde_json::from_slice(row.value())?,
            );
        }

        Ok(rows)
    }

    fn keep_by_name(
        &self,
        table: TableDefinition<&str, &[u8]>,
        name: &str,
        row: &impl Serialize,
    ) -> Result<(), StoreError> {
        let row = serde_json::to_vec(row)?;
        let write = self.database.begin_write()?;

        write.open_table(table)?.insert(name, row.as_slice())?;
        write.commit()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;
    use crate::{
        Bounds,
        schema::{ABOUT, SCHEMA_KEY},
    };

    fn store_in(folder: &TempDir) -> Store {
        Store::open(folder.path(), Bounds::default()).unwrap()
    }

    fn known() -> KnownUpdate {
        KnownUpdate {
            seen: json!({"branch": "master"}),
            path: Some("/home/pi/klipper".into()),
            virtualenv: None,
            way_back: Some(WayBack {
                branch: "master".to_owned(),
                commit: "a1".to_owned(),
                version: "v0.12.0-1".to_owned(),
                left_at: "b2".to_owned(),
            }),
            trouble: None,
        }
    }

    fn unfinished() -> UnfinishedUpdate {
        UnfinishedUpdate {
            path: "/home/pi/klipper".into(),
            branch: "master".to_owned(),
            from: "a1".to_owned(),
            to: "b2".to_owned(),
            version: "v0.12.0-1".to_owned(),
            virtualenv: None,
            requirements: None,
            services: vec!["klipper".to_owned()],
            stage: UpdateStage::Moving,
        }
    }

    #[test]
    fn an_update_that_is_settled_is_no_longer_unfinished() {
        let folder = tempfile::tempdir().unwrap();
        let store = store_in(&folder);

        store
            .keep_unfinished_update("klipper", &unfinished())
            .unwrap();
        drop(store);

        let store = store_in(&folder);
        let cut_short = store.unfinished_updates().unwrap();

        store.settle_update("klipper", &known()).unwrap();

        assert_eq!(cut_short["klipper"], unfinished());
        assert!(store.unfinished_updates().unwrap().is_empty());
        assert_eq!(store.known_updates().unwrap()["klipper"], known());
    }

    #[test]
    fn a_store_from_before_there_were_updates_is_brought_along() {
        let folder = tempfile::tempdir().unwrap();
        let store = store_in(&folder);

        store.put_api_key("key").unwrap();

        let write = store.database.begin_write().unwrap();

        assert!(write.delete_table(KNOWN_UPDATES).unwrap());
        assert!(write.delete_table(UNFINISHED_UPDATES).unwrap());

        write
            .open_table(ABOUT)
            .unwrap()
            .insert(SCHEMA_KEY, 10)
            .unwrap();
        write.commit().unwrap();
        drop(store);

        let store = store_in(&folder);

        assert!(store.known_updates().unwrap().is_empty());
        assert_eq!(store.api_key().unwrap().as_deref(), Some("key"));

        store.keep_known_update("klipper", &known()).unwrap();

        assert_eq!(store.known_updates().unwrap()["klipper"], known());
    }
}
