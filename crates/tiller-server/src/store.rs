use std::{
    error::Error as _,
    path,
    sync::Arc,
    time::{Duration, Instant},
};

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use tiller_config::FilesSection;
use tiller_store::{Bounds, Store, StoreError, StorePlace};
use tokio::{
    sync::RwLock as FairRwLock,
    task::{spawn_blocking, unconstrained},
};

use crate::{ApiError, Limits, ServerError};

pub struct StoreWork(Arc<FairRwLock<RwLock<Kept>>>);

struct Kept {
    store: Option<Store>,
    place: StorePlace,
    last_opened: Option<Instant>,
    rest: Duration,
}

impl Kept {
    fn is_in_order(&self) -> bool {
        self.store
            .as_ref()
            .is_some_and(|store| !store.must_be_opened_again())
    }

    fn mended(&mut self) -> Result<&mut Store, ApiError> {
        self.mend()?;

        self.store.as_mut().ok_or(ApiError::StoreOutOfOrder)
    }

    fn mend(&mut self) -> Result<(), ApiError> {
        if self.is_in_order() {
            return Ok(());
        }

        if self
            .last_opened
            .is_some_and(|last| last.elapsed() < self.rest)
        {
            return Err(ApiError::StoreOutOfOrder);
        }

        self.store = None;

        let opened = self.place.open_again();

        self.last_opened = Some(Instant::now());

        match opened {
            Ok(store) => {
                tracing::info!("opened the store again after a fault");
                self.store = Some(store);

                Ok(())
            }

            Err(error) => {
                let cause = error.source().map(ToString::to_string);

                tracing::warn!(%error, cause, "the store stays closed after a fault");

                Err(ApiError::StoreOutOfOrder)
            }
        }
    }
}

impl StoreWork {
    pub(crate) fn new(store: Store, limits: &Limits) -> Self {
        let kept = Kept {
            place: store.place(),
            store: Some(store),
            last_opened: None,
            rest: limits.reopen_store_every,
        };

        Self(Arc::new(FairRwLock::with_max_readers(
            RwLock::new(kept),
            limits.store_readers,
        )))
    }

    pub(crate) async fn read<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> Result<T, ApiError> + Send + 'static,
    {
        let turn = unconstrained(self.0.clone().read_owned()).await;

        off_the_runtime(move || {
            let kept = mended_among_readers(&turn)?;

            work(kept.store.as_ref().ok_or(ApiError::StoreOutOfOrder)?)
        })
        .await
    }

    pub(crate) async fn write<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Store) -> Result<T, ApiError> + Send + 'static,
    {
        let mut turn = unconstrained(self.0.clone().write_owned()).await;

        off_the_runtime(move || work(turn.get_mut().mended()?)).await
    }

    pub(crate) async fn write_if<T, F>(
        &self,
        may: impl Future<Output = Result<(), ApiError>>,
        work: F,
    ) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Store) -> Result<T, ApiError> + Send + 'static,
    {
        let mut turn = unconstrained(self.0.clone().write_owned()).await;

        let mut turn = off_the_runtime(move || {
            turn.get_mut().mend()?;

            Ok(turn)
        })
        .await?;

        may.await?;

        off_the_runtime(move || work(turn.get_mut().mended()?)).await
    }
}

fn mended_among_readers(kept: &RwLock<Kept>) -> Result<RwLockReadGuard<'_, Kept>, ApiError> {
    let found = kept.read();

    if found.is_in_order() {
        return Ok(found);
    }

    drop(found);

    let mut alone = kept.write();

    alone.mend()?;

    Ok(RwLockWriteGuard::downgrade(alone))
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
