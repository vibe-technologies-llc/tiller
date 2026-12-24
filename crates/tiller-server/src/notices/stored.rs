use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use super::{receiver::Receiver, watcher::Kept};

pub const NAMESPACE: &str = "notices";

const RECEIVERS: &str = "receivers";
const TOLD: &str = "told";

pub fn receivers(store: &Store) -> Vec<Receiver> {
    let records = read::<Map<String, Value>>(store, RECEIVERS)
        .inspect_err(|error| tracing::warn!(%error, "the receivers of notices were not read"))
        .ok()
        .flatten()
        .unwrap_or_default();

    let mut receivers = records
        .into_iter()
        .filter_map(|(id, record)| {
            serde_json::from_value::<Receiver>(record)
                .inspect_err(|error| {
                    let place = error.classify();

                    tracing::warn!(id, ?place, "a stored receiver of notices cannot be read");
                })
                .ok()
        })
        .collect::<Vec<_>>();

    receivers.sort_by(|one, other| one.added.total_cmp(&other.added));
    receivers
}

pub fn save(store: &Store, receiver: &Receiver) -> Result<(), StoreError> {
    store.insert(
        &Namespace::parse(NAMESPACE)?,
        &key_of(&receiver.id)?,
        &serde_json::to_value(receiver)?,
    )
}

pub fn remove(store: &Store, id: &str) -> Result<(), StoreError> {
    store.remove(&Namespace::parse(NAMESPACE)?, &key_of(id)?)?;

    Ok(())
}

pub fn what_was_told(store: &Store) -> Result<Option<Kept>, StoreError> {
    read(store, TOLD)
}

pub fn keep_what_was_told(store: &Store, told: Option<&Kept>) -> Result<(), StoreError> {
    let namespace = Namespace::parse(NAMESPACE)?;
    let key = KeyPath::listed(vec![TOLD.to_owned()])?;

    let Some(told) = told else {
        return match store.remove(&namespace, &key) {
            Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => Ok(()),
            removed => removed.map(|_| ()),
        };
    };

    store.insert(&namespace, &key, &serde_json::to_value(told)?)
}

pub fn key_of(id: &str) -> Result<KeyPath, StoreError> {
    KeyPath::listed(vec![RECEIVERS.to_owned(), id.to_owned()])
}

fn read<T: DeserializeOwned>(store: &Store, key: &str) -> Result<Option<T>, StoreError> {
    let key = KeyPath::listed(vec![key.to_owned()])?;

    match store.get(&Namespace::parse(NAMESPACE)?, &key) {
        Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => Ok(None),
        found => Ok(Some(serde_json::from_value(found?)?)),
    }
}
