mod accounts;
mod place;

use std::{
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use redb::{
    Builder, CompactionMode, Database, Key, ReadableDatabase as _, ReadableTable, TableDefinition,
    TableError, WriteTransaction,
};
use serde_json::{Map, Value};

pub use self::{
    accounts::{PrinterSeed, SigningKey, User},
    place::StorePlace,
};
use crate::{
    BackupName, Bounds, KeyPath, Namespace, Restored, StoreError,
    backup::{BackupFolder, Staged, failed_at, made_private},
    job::interrupt_what_is_in_progress,
    nested::{self, NotAnObject},
    schema::{
        ABOUT, ITEMS, JOBS, Knows, SCHEMA, SCHEMA_KEY, USERS, replace_all_but_about, upgrade,
    },
};

const FILE: &str = "tiller.redb";
const FILE_BEING_RESTORED: &str = "tiller.redb.restoring";
const BACKUPS: &str = "backup/database";

const OPEN_TO_OTHERS: u32 = 0o077;

const CACHE_BYTES: usize = 16 * 1024 * 1024;
const DEEPEST: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compacted {
    pub bytes_before: u64,
    pub bytes_after: u64,
}

#[derive(Debug)]
pub struct Store {
    pub(crate) database: Database,
    folder: PathBuf,
    backups: BackupFolder,
    pub(crate) bounds: Bounds,
}

impl Store {
    pub fn open(folder: &Path, bounds: Bounds) -> Result<Self, StoreError> {
        fs::create_dir_all(folder).map_err(failed_at(folder))?;

        let path = folder.join(FILE);

        made_private(&path)?;

        let database = careful()
            .create(&path)
            .map_err(|source| StoreError::Open { path, source })?;

        Self::around(database, folder, bounds)
    }

    fn around(database: Database, folder: &Path, bounds: Bounds) -> Result<Self, StoreError> {
        settle_schema(&database)?;

        Ok(Self {
            database,
            folder: folder.to_owned(),
            backups: BackupFolder::new(folder.join(BACKUPS)),
            bounds,
        })
    }

    pub fn is_open_to_others(&self) -> bool {
        fs::metadata(self.folder.join(FILE))
            .is_ok_and(|found| found.permissions().mode() & OPEN_TO_OTHERS != 0)
    }

    pub fn namespaces(&self) -> Result<Vec<String>, StoreError> {
        namespaces_in(&self.database.begin_read()?.open_table(ITEMS)?)
    }

    pub fn whole(&self, namespace: &Namespace) -> Result<Map<String, Value>, StoreError> {
        let items = self.database.begin_read()?.open_table(ITEMS)?;
        let after = right_after(namespace.as_str());

        let mut records = Map::new();

        for entry in items.range((namespace.as_str(), "")..(after.as_str(), ""))? {
            let (key, record) = entry?;

            records.insert(
                key.value().1.to_owned(),
                serde_json::from_slice(record.value())?,
            );
        }

        if records.is_empty() {
            return Err(StoreError::NamespaceMissing(namespace.to_string()));
        }

        Ok(records)
    }

    pub fn get(&self, namespace: &Namespace, key: &KeyPath) -> Result<Value, StoreError> {
        let items = self.database.begin_read()?.open_table(ITEMS)?;

        record_in(&items, namespace, key)?
            .and_then(|record| nested::find(record, key.below()))
            .ok_or_else(|| missing(namespace, key))
    }

    pub fn insert(
        &self,
        namespace: &Namespace,
        key: &KeyPath,
        value: &Value,
    ) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        self.insert_in(&write, namespace, key, value)?;
        write.commit()?;

        Ok(())
    }

    pub(crate) fn insert_in(
        &self,
        write: &WriteTransaction,
        namespace: &Namespace,
        key: &KeyPath,
        value: &Value,
    ) -> Result<(), StoreError> {
        if key.below().len() + nested::depth(value) > DEEPEST {
            return Err(StoreError::TooDeep { limit: DEEPEST });
        }

        self.make_room_for(write, namespace)?;

        if key.below().is_empty() {
            return self.write_record(write, namespace, key, value);
        }

        let mut fields = match record_in(&write.open_table(ITEMS)?, namespace, key)? {
            Some(Value::Object(fields)) => fields,
            _ => Map::new(),
        };

        nested::place(&mut fields, key.below(), value.clone()).map_err(
            |NotAnObject { depth }| StoreError::NotAnObject {
                namespace: namespace.to_string(),
                key: key.down_to(depth),
            },
        )?;

        self.write_record(write, namespace, key, &Value::Object(fields))
    }

    pub fn remove(&self, namespace: &Namespace, key: &KeyPath) -> Result<Value, StoreError> {
        let write = self.database.begin_write()?;

        let mut record = record_in(&write.open_table(ITEMS)?, namespace, key)?
            .ok_or_else(|| missing(namespace, key))?;

        let removed = if key.below().is_empty() {
            record.take()
        } else {
            nested::take(&mut record, key.below()).ok_or_else(|| missing(namespace, key))?
        };

        let nothing_is_left =
            key.below().is_empty() || record.as_object().is_some_and(Map::is_empty);

        if nothing_is_left {
            write
                .open_table(ITEMS)?
                .remove((namespace.as_str(), key.record()))?;
        } else {
            self.write_record(&write, namespace, key, &record)?;
        }

        write.commit()?;

        Ok(removed)
    }

    pub fn compact(&mut self) -> Result<Compacted, StoreError> {
        let bytes_before = self.bytes_on_disk()?;

        self.database.compact(CompactionMode::Balanced)?;

        Ok(Compacted {
            bytes_before,
            bytes_after: self.bytes_on_disk()?,
        })
    }

    pub fn backups(&self) -> Result<Vec<BackupName>, StoreError> {
        self.backups.names()
    }

    pub fn back_up(&self, name: &BackupName) -> Result<PathBuf, StoreError> {
        let staged = self.backups.staged()?;
        let unopened = |source| StoreError::Open {
            path: staged.path().to_owned(),
            source,
        };

        let copy = careful().create(staged.path()).map_err(unopened)?;

        settle_schema(&copy)?;
        copy_everything(&self.database, &copy)?;
        copy.close().map_err(unopened)?;

        self.backups.keep(&staged, name)
    }

    pub fn delete_backup(&self, name: &BackupName) -> Result<PathBuf, StoreError> {
        self.backups.delete(name)
    }

    pub fn restore(&self, name: &BackupName) -> Result<Restored, StoreError> {
        let told_apart = || name.as_str().to_owned();

        if !self.backups.holds(name) {
            return Err(StoreError::NothingToRestore(told_apart()));
        }

        let staged = Staged::at(self.folder.join(FILE_BEING_RESTORED))?;

        staged.fill_from(&self.backups.path_of(name))?;

        let backup =
            careful()
                .open(staged.path())
                .map_err(|source| StoreError::BackupUnreadable {
                    name: told_apart(),
                    source,
                })?;

        if schema_of(&backup)?.is_none() {
            return Err(StoreError::BackupOfSomethingElse(told_apart()));
        }

        let knows = Knows {
            accounts: has_table(&backup, USERS)?,
            jobs: has_table(&backup, JOBS)?,
        };

        settle_schema(&backup)?;

        self.replace_what_it_knows(&backup, knows)
    }

    fn replace_what_it_knows(
        &self,
        backup: &Database,
        knows: Knows,
    ) -> Result<Restored, StoreError> {
        let write = self.database.begin_write()?;
        let in_use = accounts::signing_keys_in(&write)?;
        let tables = replace_all_but_about(&write, &backup.begin_read()?, knows)?;
        let namespaces = namespaces_in(&write.open_table(ITEMS)?)?;

        accounts::drop_signing_keys_not_in(&write, &in_use)?;

        if knows.jobs {
            interrupt_what_is_in_progress(&write)?;
        }

        write.commit()?;

        Ok(Restored { tables, namespaces })
    }

    fn make_room_for(
        &self,
        write: &WriteTransaction,
        namespace: &Namespace,
    ) -> Result<(), StoreError> {
        let items = write.open_table(ITEMS)?;

        let is_known = first_from(&items, namespace.as_str())?
            .is_some_and(|found| found == namespace.as_str());

        if !is_known && namespaces_in(&items)?.len() >= self.bounds.namespaces {
            return Err(StoreError::TooManyNamespaces {
                limit: self.bounds.namespaces,
            });
        }

        Ok(())
    }

    fn write_record(
        &self,
        write: &WriteTransaction,
        namespace: &Namespace,
        key: &KeyPath,
        record: &Value,
    ) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(record)?;

        if bytes.len() > self.bounds.record_bytes {
            return Err(StoreError::RecordTooLarge {
                record: key.record().to_owned(),
                limit: self.bounds.record_bytes,
            });
        }

        write
            .open_table(ITEMS)?
            .insert((namespace.as_str(), key.record()), bytes.as_slice())?;

        Ok(())
    }

    fn bytes_on_disk(&self) -> Result<u64, StoreError> {
        let path = self.folder.join(FILE);

        fs::metadata(&path)
            .map(|found| found.len())
            .map_err(failed_at(&path))
    }
}

fn careful() -> Builder {
    let mut builder = Builder::new();

    builder
        .set_cache_size(CACHE_BYTES)
        .set_check_integrity_on_open(true);
    builder
}

fn settle_schema(database: &Database) -> Result<(), StoreError> {
    if schema_of(database)? == Some(SCHEMA) {
        return Ok(());
    }

    let write = database.begin_write()?;

    let found = write
        .open_table(ABOUT)?
        .get(SCHEMA_KEY)?
        .map_or(0, |schema| schema.value());

    if found > SCHEMA {
        return Err(StoreError::NewerSchema {
            found,
            supported: SCHEMA,
        });
    }

    upgrade(&write, found)?;
    write.open_table(ABOUT)?.insert(SCHEMA_KEY, SCHEMA)?;
    write.commit()?;

    Ok(())
}

fn schema_of(database: &Database) -> Result<Option<u32>, StoreError> {
    match database.begin_read()?.open_table(ABOUT) {
        Ok(about) => Ok(about.get(SCHEMA_KEY)?.map(|schema| schema.value())),
        Err(TableError::Storage(error)) => Err(error.into()),
        Err(_) => Ok(None),
    }
}

fn has_table<K: Key + 'static, V: redb::Value + 'static>(
    database: &Database,
    table: TableDefinition<K, V>,
) -> Result<bool, StoreError> {
    match database.begin_read()?.open_table(table) {
        Ok(_) => Ok(true),
        Err(TableError::TableDoesNotExist(_)) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn copy_everything(from: &Database, to: &Database) -> Result<(), StoreError> {
    let write = to.begin_write()?;

    replace_all_but_about(&write, &from.begin_read()?, Knows::EVERYTHING)?;
    write.commit()?;

    Ok(())
}

pub(crate) fn record_in(
    items: &impl ReadableTable<(&'static str, &'static str), &'static [u8]>,
    namespace: &Namespace,
    key: &KeyPath,
) -> Result<Option<Value>, StoreError> {
    items
        .get((namespace.as_str(), key.record()))?
        .map(|record| serde_json::from_slice(record.value()).map_err(StoreError::from))
        .transpose()
}

fn namespaces_in(
    items: &impl ReadableTable<(&'static str, &'static str), &'static [u8]>,
) -> Result<Vec<String>, StoreError> {
    let mut namespaces = Vec::new();
    let mut next = first_from(items, "")?;

    while let Some(namespace) = next {
        next = first_from(items, &right_after(&namespace))?;
        namespaces.push(namespace);
    }

    Ok(namespaces)
}

fn first_from(
    items: &impl ReadableTable<(&'static str, &'static str), &'static [u8]>,
    namespace: &str,
) -> Result<Option<String>, StoreError> {
    match items.range((namespace, "")..)?.next() {
        Some(entry) => Ok(Some(entry?.0.value().0.to_owned())),
        None => Ok(None),
    }
}

fn right_after(namespace: &str) -> String {
    format!("{namespace}\0")
}

fn missing(namespace: &Namespace, key: &KeyPath) -> StoreError {
    StoreError::KeyMissing {
        namespace: namespace.to_string(),
        key: key.to_string(),
    }
}

#[cfg(test)]
mod tests;
