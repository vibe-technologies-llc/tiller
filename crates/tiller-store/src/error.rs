use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("could not open the store at {}", path.display())]
    Open {
        path: PathBuf,
        #[source]
        source: redb::DatabaseError,
    },
    #[error("the store was written by a newer tiller: schema {found}, this one knows {supported}")]
    NewerSchema { found: u32, supported: u32 },
    #[error("a transaction could not begin")]
    Transaction(#[from] Box<redb::TransactionError>),
    #[error("a table could not be opened")]
    Table(#[from] redb::TableError),
    #[error("the store could not be read or written")]
    Storage(#[from] redb::StorageError),
    #[error("a change could not be committed")]
    Commit(#[from] redb::CommitError),
    #[error("the store could not be compacted")]
    Compact(#[from] redb::CompactionError),
    #[error("a stored value is not json")]
    Value(#[from] serde_json::Error),
    #[error("could not work with {}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("a namespace needs a name")]
    NamespaceUnnamed,
    #[error("the name of the namespace is longer than {limit} bytes")]
    NamespaceTooLong { limit: usize },
    #[error("Namespace {0} not found")]
    NamespaceMissing(String),
    #[error("there are {limit} namespaces already, no more fit")]
    TooManyNamespaces { limit: usize },
    #[error("Invalid Key Format: '{0}'")]
    InvalidKey(String),
    #[error("the key is longer than {limit} bytes")]
    KeyTooLong { limit: usize },
    #[error("Key '{key}' in namespace '{namespace}' not found")]
    KeyMissing { namespace: String, key: String },
    #[error(
        "Item at key '{key}' in namespace '{namespace}' is not a dictionary object, cannot insert"
    )]
    NotAnObject { namespace: String, key: String },
    #[error("the value would be nested deeper than {limit} levels")]
    TooDeep { limit: usize },
    #[error("the value stored at '{record}' would be larger than {limit} bytes")]
    RecordTooLarge { record: String, limit: usize },
    #[error("Invalid name {0}.")]
    InvalidBackupName(String),
    #[error("the name of the backup is longer than {limit} bytes")]
    BackupNameTooLong { limit: usize },
    #[error("Backup file {0} does not exist")]
    BackupMissing(String),
    #[error("Restoration File {0} does not exist")]
    NothingToRestore(String),
    #[error("{name} is damaged or was not made by tiller")]
    BackupUnreadable {
        name: String,
        #[source]
        source: redb::DatabaseError,
    },
    #[error("{0} holds no store of tiller's")]
    BackupOfSomethingElse(String),
}

impl StoreError {
    pub fn is_open_elsewhere(&self) -> bool {
        matches!(
            self,
            Self::Open {
                source: redb::DatabaseError::DatabaseAlreadyOpen,
                ..
            }
        )
    }

    pub(crate) fn is_about_what_was_given(&self) -> bool {
        matches!(
            self,
            Self::NamespaceUnnamed
                | Self::NamespaceTooLong { .. }
                | Self::TooManyNamespaces { .. }
                | Self::InvalidKey(_)
                | Self::KeyTooLong { .. }
                | Self::NotAnObject { .. }
                | Self::TooDeep { .. }
                | Self::RecordTooLarge { .. }
        )
    }

    pub fn is_a_fault_of_the_disk(&self) -> bool {
        matches!(
            self,
            Self::Open { .. }
                | Self::Transaction(_)
                | Self::Table(redb::TableError::Storage(_))
                | Self::Storage(_)
                | Self::Commit(_)
                | Self::Compact(_)
                | Self::Io { .. }
        )
    }
}

impl From<redb::TransactionError> for StoreError {
    fn from(source: redb::TransactionError) -> Self {
        Self::Transaction(Box::new(source))
    }
}
