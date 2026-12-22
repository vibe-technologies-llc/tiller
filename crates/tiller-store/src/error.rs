use std::path::PathBuf;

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
    #[error("a stored value is not json")]
    Value(#[from] serde_json::Error),
}

impl From<redb::TransactionError> for StoreError {
    fn from(source: redb::TransactionError) -> Self {
        Self::Transaction(Box::new(source))
    }
}
