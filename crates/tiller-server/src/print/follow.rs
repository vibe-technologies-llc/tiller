use std::convert::Infallible;

use tiller_machine::{Process, Sighting};
use tiller_store::{KnownProcess, LastPrint};
use tokio::time::{Instant, sleep, timeout};

use crate::{ApiError, App, until::until};

pub async fn follow(app: &App) -> Infallible {
    let print = app.print();
    let mut snapshots = app.klippy().watch();
    let mut met = None;
    let mut save_again_at = None;

    loop {
        let klipper = snapshots.borrow_and_update().klippers_process();

        if klipper != met {
            met = klipper;

            if let Some(id) = klipper {
                print.meet(identify(app, id).await);
            }
        }

        let _learnt = print.current();
        let left_behind = print.out_of_reach_at(app.host().now().unix);

        if let Some(last) = &left_behind
            && is_over(app, last).await
        {
            tracing::info!(file = last.file, "a print klipper left behind is let go");
            print.let_go(last);
        }

        if save_again_at.is_none_or(|at| at <= Instant::now()) {
            save_again_at = keep(app)
                .await
                .is_err()
                .then(|| Instant::now() + app.limits().save_again_after);
        }

        tokio::select! {
            _ = snapshots.changed() => {}
            () = print.has_changed(), if save_again_at.is_none() => {}
            () = until(save_again_at) => {}
            () = sleep(app.limits().look_for_klipper_every), if left_behind.is_some() => {}
        }
    }
}

async fn identify(app: &App, process: u32) -> Option<KnownProcess> {
    match app.host().machine().identify(process).await {
        Ok(found) => found.map(|Process { id, started, boot }| KnownProcess { id, started, boot }),

        Err(error) => {
            tracing::warn!(%error, "klipper's process was not looked at");
            None
        }
    }
}

async fn is_over(app: &App, print: &LastPrint) -> bool {
    match sighting_of(app, print.klipper.clone()).await {
        Sighting::Alive => false,
        Sighting::Gone => true,

        Sighting::OutOfSight => print.out_of_reach_since.is_some_and(|since| {
            app.host().now().unix - since >= app.limits().print_out_of_sight.as_secs_f64()
        }),
    }
}

async fn sighting_of(app: &App, klipper: Option<KnownProcess>) -> Sighting {
    let Some(KnownProcess { id, started, boot }) = klipper else {
        return Sighting::OutOfSight;
    };

    app.host()
        .machine()
        .look_for(Process { id, started, boot })
        .await
        .unwrap_or(Sighting::OutOfSight)
}

async fn keep(app: &App) -> Result<(), ApiError> {
    if app.print().is_on_disk() {
        return Ok(());
    }

    let last = app.print().hand_to_disk();
    let kept = app
        .store()
        .write(move |store| {
            store.keep_last_print(last.as_ref())?;

            Ok(last)
        })
        .await
        .inspect_err(|error| tracing::warn!(%error, "whether a print is on was not saved"))?;

    app.print().is_saved(kept);

    Ok(())
}

pub async fn keep_at_the_end(app: &App) {
    let _learnt = app.print().current();

    if timeout(app.limits().farewell, keep(app)).await.is_err() {
        tracing::warn!("stopping before it was saved whether a print is on");
    }
}
