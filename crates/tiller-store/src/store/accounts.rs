use std::{
    collections::HashMap,
    fmt::{self, Debug, Formatter},
};

use redb::{ReadableDatabase as _, ReadableTable, WriteTransaction};
use serde::{Deserialize, Serialize};

use super::Store;
use crate::{
    StoreError,
    schema::{ACCESS, PRINTER_SEED, USERS},
};

const API_KEY: &str = "api_key";

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SigningKey {
    pub id: String,
    pub seed: [u8; 32],
}

impl Debug for SigningKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SigningKey")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
pub struct User {
    #[serde(skip)]
    pub name: String,
    pub password_hash: String,
    pub created_on: f64,
    pub signing_key: Option<SigningKey>,
}

impl Debug for User {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("User")
            .field("name", &self.name)
            .field("created_on", &self.created_on)
            .field("signing_key", &self.signing_key)
            .finish_non_exhaustive()
    }
}

pub struct PrinterSeed(pub [u8; 32]);

impl Store {
    pub fn printer_seed(&self) -> Result<Option<PrinterSeed>, StoreError> {
        let table = self.database.begin_read()?.open_table(PRINTER_SEED)?;

        Ok(table.get(())?.map(|seed| PrinterSeed(*seed.value())))
    }

    pub fn put_printer_seed(&mut self, seed: &PrinterSeed) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        write.open_table(PRINTER_SEED)?.insert((), &seed.0)?;
        write.commit()?;

        Ok(())
    }

    pub fn users(&self) -> Result<Vec<User>, StoreError> {
        users_in(&self.database.begin_read()?.open_table(USERS)?)
    }

    pub fn put_user(&self, user: &User) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        put_user_in(&write, user)?;
        write.commit()?;

        Ok(())
    }

    pub fn remove_user(&self, name: &str) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        write.open_table(USERS)?.remove(name)?;
        write.commit()?;

        Ok(())
    }

    pub fn api_key(&self) -> Result<Option<String>, StoreError> {
        let access = self.database.begin_read()?.open_table(ACCESS)?;

        Ok(access.get(API_KEY)?.map(|key| key.value().to_owned()))
    }

    pub fn put_api_key(&self, key: &str) -> Result<(), StoreError> {
        let write = self.database.begin_write()?;

        write.open_table(ACCESS)?.insert(API_KEY, key)?;
        write.commit()?;

        Ok(())
    }
}

pub(super) fn signing_keys_in(
    write: &WriteTransaction,
) -> Result<HashMap<String, SigningKey>, StoreError> {
    let users = users_in(&write.open_table(USERS)?)?;

    Ok(users
        .into_iter()
        .filter_map(|user| Some((user.name, user.signing_key?)))
        .collect())
}

pub(super) fn drop_signing_keys_not_in(
    write: &WriteTransaction,
    in_use: &HashMap<String, SigningKey>,
) -> Result<(), StoreError> {
    let users = users_in(&write.open_table(USERS)?)?;

    for mut user in users {
        if user.signing_key.is_some() && user.signing_key.as_ref() != in_use.get(&user.name) {
            user.signing_key = None;
            put_user_in(write, &user)?;
        }
    }

    Ok(())
}

fn put_user_in(write: &WriteTransaction, user: &User) -> Result<(), StoreError> {
    write
        .open_table(USERS)?
        .insert(user.name.as_str(), serde_json::to_vec(user)?.as_slice())?;

    Ok(())
}

fn users_in(
    table: &impl ReadableTable<&'static str, &'static [u8]>,
) -> Result<Vec<User>, StoreError> {
    table
        .iter()?
        .map(|entry| {
            let (name, record) = entry?;

            Ok(User {
                name: name.value().to_owned(),
                ..serde_json::from_slice(record.value())?
            })
        })
        .collect()
}
