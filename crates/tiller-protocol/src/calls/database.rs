use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Call;

pub const PRICES_NAMESPACE: &str = "tiller_prices";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SettingsChanged {
    pub namespace: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    untagged,
    expecting = "Value for argument 'key' is an invalid type: a string or a list of strings is wanted"
)]
pub enum ItemKey {
    Dotted(String),
    Listed(Vec<String>),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListDatabase {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DatabaseList {
    pub namespaces: Vec<String>,
    #[serde(default)]
    pub backups: Vec<String>,
}

impl Call for ListDatabase {
    const METHOD: &'static str = "server.database.list";

    type Reply = DatabaseList;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct DatabaseItem {
    pub namespace: String,
    pub key: Option<ItemKey>,
    pub value: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetItem {
    pub namespace: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<ItemKey>,
}

impl Call for GetItem {
    const METHOD: &'static str = "server.database.get_item";

    type Reply = DatabaseItem;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PostItem {
    pub namespace: String,
    pub key: ItemKey,
    pub value: Value,
}

impl Call for PostItem {
    const METHOD: &'static str = "server.database.post_item";

    type Reply = DatabaseItem;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteItem {
    pub namespace: String,
    pub key: ItemKey,
}

impl Call for DeleteItem {
    const METHOD: &'static str = "server.database.delete_item";

    type Reply = DatabaseItem;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct CompactDatabase {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DatabaseCompacted {
    pub previous_size: u64,
    pub new_size: u64,
}

impl Call for CompactDatabase {
    const METHOD: &'static str = "server.database.compact";

    type Reply = DatabaseCompacted;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DatabaseBackup {
    pub backup_path: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BackUpDatabase {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
}

impl Call for BackUpDatabase {
    const METHOD: &'static str = "server.database.post_backup";

    type Reply = DatabaseBackup;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteDatabaseBackup {
    pub filename: String,
}

impl Call for DeleteDatabaseBackup {
    const METHOD: &'static str = "server.database.delete_backup";

    type Reply = DatabaseBackup;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RestoreDatabase {
    pub filename: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DatabaseRestored {
    pub restored_tables: Vec<String>,
    pub restored_namespaces: Vec<String>,
}

impl Call for RestoreDatabase {
    const METHOD: &'static str = "server.database.restore";

    type Reply = DatabaseRestored;
}
