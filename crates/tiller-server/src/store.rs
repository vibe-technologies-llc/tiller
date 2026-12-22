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
    pub(crate) fn open(
        section: &FilesSection,
        bounds: Bounds,
        readers: u32,
    ) -> Result<Self, ServerError> {
        let folder = section.data_folder().ok_or(ServerError::NoDataFolder)?;
        let folder = path::absolute(&folder).map_err(|source| StoreError::Io {
            path: folder,
            source,
        })?;

        let store = Store::open(&folder, bounds)?;

        Ok(Self(Arc::new(RwLock::with_max_readers(store, readers))))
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
