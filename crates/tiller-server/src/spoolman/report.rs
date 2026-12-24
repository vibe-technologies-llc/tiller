use std::{convert::Infallible, future::pending};

use thiserror::Error;
use tiller_store::OwedLength;
use tokio::time::sleep;

use super::{
    Spoolman, forget,
    keep::{save, save_before_sending},
    server::Spool,
    trouble::Trouble,
};
use crate::{ApiError, App, SpoolmanTrouble};

#[derive(Debug, Error)]
enum Halt {
    #[error("nothing is sent before it is saved what is")]
    ByTheStore(#[from] ApiError),
    #[error(transparent)]
    BySpoolman(#[from] SpoolmanTrouble),
}

pub async fn report(app: &App, spoolman: &Spoolman) -> Infallible {
    let mut connected = spoolman.connected.subscribe();
    let mut trouble = Trouble::of("the filament used is not told to spoolman");

    loop {
        if spoolman.ledger.lock().unsettled().is_some() {
            sleep(app.limits().spoolman_settles_within).await;
        }

        if connected.wait_for(|connected| *connected).await.is_err() {
            pending::<()>().await;
        }

        match send_what_is_owed(app, spoolman).await {
            Ok(()) => trouble.is_over(),
            Err(error) => trouble.tell(&error),
        }

        sleep(spoolman.report_every).await;
    }
}

async fn send_what_is_owed(app: &App, spoolman: &Spoolman) -> Result<(), Halt> {
    let unsettled = spoolman.ledger.lock().unsettled();

    if let Some(sent) = unsettled {
        match spoolman.server.look_at(sent.spool).await? {
            Spool::Has { used } => spoolman.ledger.lock().settle(used),
            Spool::IsGone => forget(app, spoolman, sent.spool),
        }
    }

    let (due, has_a_window) = {
        let ledger = spoolman.ledger.lock();

        (ledger.due(), ledger.has_a_window())
    };

    if due.is_empty() && has_a_window {
        save(app, spoolman).await?;
    }

    for due in due {
        send(app, spoolman, due).await?;
    }

    Ok(())
}

async fn send(app: &App, spoolman: &Spoolman, due: OwedLength) -> Result<(), Halt> {
    let Spool::Has { used } = spoolman.server.look_at(due.spool).await? else {
        forget(app, spoolman, due.spool);

        return Ok(());
    };

    let is_on_disk = spoolman.ledger.lock().begin(due, used);

    if !is_on_disk {
        save_before_sending(app, due.spool, used).await?;

        if !spoolman.ledger.lock().begin(due, used) {
            return Ok(());
        }
    }

    match spoolman.server.use_length(due.spool, due.length).await {
        Ok(Spool::Has { used }) => spoolman.ledger.lock().is_taken(used),
        Ok(Spool::IsGone) => forget(app, spoolman, due.spool),
        Err(error) if error.may_have_been_done() => return Err(error.into()),

        Err(error) => {
            spoolman.ledger.lock().is_not_taken();

            return Err(error.into());
        }
    }

    Ok(())
}
