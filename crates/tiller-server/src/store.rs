use std::{error::Error as _, path, sync::Arc};

use tiller_config::FilesSection;
use tiller_store::{Bounds, Store, StoreError};
use tokio::{
    sync::RwLock,
    task::{spawn_blocking, unconstrained},
};

use crate::{ApiError, ServerError};

pub struct StoreWork(Arc<RwLock<Store>>);

impl StoreWork {
    pub(crate) fn new(store: Store, readers: u32) -> Self {
        Self(Arc::new(RwLock::with_max_readers(store, readers)))
    }

    pub(crate) async fn read<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> Result<T, ApiError> + Send + 'static,
    {
        let store = unconstrained(self.0.clone().read_owned()).await;

        off_the_runtime(move || work(&store)).await
    }

    pub(crate) async fn write<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Store) -> Result<T, ApiError> + Send + 'static,
    {
        let mut store = unconstrained(self.0.clone().write_owned()).await;

        off_the_runtime(move || work(&mut store)).await
    }
}

pub fn open(section: &FilesSection, bounds: Bounds) -> Result<Store, ServerError> {
    let folder = section.data_folder().ok_or(ServerError::NoDataFolder)?;
    let folder = path::absolute(&folder).map_err(|source| StoreError::Io {
        path: folder,
        source,
    })?;

    let store = Store::open(&folder, bounds)?;

    if store.is_open_to_others() {
        tracing::warn!(
            folder = %folder.display(),
            "others on this machine can read the store, password hashes and keys included"
        );
    }

    Ok(store)
}

async fn off_the_runtime<T, F>(work: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ApiError> + Send + 'static,
{
    let done = spawn_blocking(move || {
        work().inspect_err(|error| {
            if let Some(cause) = error.source() {
                tracing::warn!(%cause, "work on the store failed");
            }
        })
    });

    done.await.map_err(|_| ApiError::HandlerPanicked)?
}
