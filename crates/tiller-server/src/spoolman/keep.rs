use std::convert::Infallible;

use tiller_store::{SpoolUse, Store, StoreError};
use tokio::time::{Instant, sleep, sleep_until, timeout};

use super::Spoolman;
use crate::{ApiError, App};

impl Spoolman {
    fn write_to(&self, store: &Store) -> Result<(), StoreError> {
        let now = {
            let mut ledger = self.ledger.lock();

            ledger.close_the_window();
            ledger.to_keep()
        };

        self.write(store, now)
    }

    fn write_before_sending(&self, store: &Store, spool: i64, used: f64) -> Result<(), StoreError> {
        let now = self.ledger.lock().to_keep_before_sending(spool, used);

        self.write(store, now)?;
        self.ledger.lock().open_a_window(spool, used);

        Ok(())
    }

    fn write(&self, store: &Store, now: SpoolUse) -> Result<(), StoreError> {
        *self.on_disk.lock() = None;
        store.keep_spool_use(&now)?;
        *self.on_disk.lock() = Some(now);

        Ok(())
    }

    fn is_on_disk(&self) -> bool {
        let now = self.ledger.lock().to_keep();

        self.on_disk.lock().as_ref() == Some(&now)
    }
}

pub async fn save(app: &App, spoolman: &Spoolman) -> Result<(), ApiError> {
    if spoolman.is_on_disk() {
        return Ok(());
    }

    keep(app, Spoolman::write_to).await
}

pub async fn save_before_sending(app: &App, spool: i64, used: f64) -> Result<(), ApiError> {
    keep(app, move |spoolman, store| {
        spoolman.write_before_sending(store, spool, used)
    })
    .await
}

async fn keep(
    app: &App,
    write: impl FnOnce(&Spoolman, &Store) -> Result<(), StoreError> + Send + 'static,
) -> Result<(), ApiError> {
    let in_its_turn = app.clone();

    app.store()
        .write(move |store| match in_its_turn.spoolman() {
            Some(spoolman) => Ok(write(spoolman, store)?),
            None => Ok(()),
        })
        .await
        .inspect_err(|error| tracing::warn!(%error, "the filament used was not saved"))
}

pub async fn keep_saved(app: &App, spoolman: &Spoolman) -> Infallible {
    loop {
        let every_now_and_then = Instant::now() + app.limits().keep_spool_use_every;

        tokio::select! {
            () = spoolman.is_to_be_saved.notified() => {}
            () = sleep_until(every_now_and_then) => {}
        }

        while save(app, spoolman).await.is_err() {
            sleep(app.limits().save_again_after).await;
        }
    }
}

pub async fn keep_at_the_end(app: &App) {
    let Some(spoolman) = app.spoolman() else {
        return;
    };

    spoolman.follow(app);

    if timeout(app.limits().farewell, save(app, spoolman))
        .await
        .is_err()
    {
        tracing::warn!("stopping before the filament used was saved");
    }
}
