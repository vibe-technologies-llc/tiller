use std::{convert::Infallible, future::pending};

use tiller_files::Root;
use tokio::time::Instant;

use super::announce::announce_root;
use crate::{
    App,
    files::{KlippersPlaces, Pace, Told},
    until::until,
};

pub async fn follow(app: &App) -> Infallible {
    let mut snapshots = app.firmware().watch();
    let mut last = None;
    let mut unsaved = None;
    let mut save_again_at = None;

    loop {
        let said_something_new = async {
            snapshots
                .wait_for(|snapshot| Told::by(snapshot) != last)
                .await
                .map(|snapshot| Told::by(&snapshot))
        };

        tokio::select! {
            told = said_something_new => {
                let Ok(told) = told else {
                    pending::<()>().await;
                    continue;
                };

                if let Some(told) = told.clone()
                    && let Some(places) = serve(app, told).await
                {
                    unsaved = Some(places);
                }

                last = told;
            }

            () = until(save_again_at) => {}
        }

        save_again_at = None;

        if let Some(places) = unsaved.take()
            && !is_over_with(app, places.clone()).await
        {
            unsaved = Some(places);
            save_again_at = Some(Instant::now() + app.limits().save_again_after);
        }
    }
}

async fn is_over_with(app: &App, places: KlippersPlaces) -> bool {
    let saved = app.store().write(move |store| places.remember(store)).await;

    saved
        .inspect_err(|error| tracing::warn!(%error, "klipper's folders were not saved"))
        .map_or_else(|error| !error.is_a_fault_of_the_store(), |()| true)
}

async fn serve(app: &App, told: Told) -> Option<KlippersPlaces> {
    let serving = app.clone();

    let served = app
        .files()
        .run(Pace::Quick, move |_| {
            Ok(serving.files().follow_klipper(&told))
        })
        .await;

    let Ok((to_remember, appeared)) = served else {
        return None;
    };

    for root in appeared {
        tell_of(app, &root).await;
    }

    to_remember
}

async fn tell_of(app: &App, root: &Root) {
    tracing::info!(
        root = root.name(),
        folder = %root.folder().display(),
        "serving files"
    );

    announce_root(app, root.name()).await;
}
