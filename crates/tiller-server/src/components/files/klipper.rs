use std::{convert::Infallible, future::pending};

use tiller_files::Root;

use super::announce::announce_root;
use crate::{
    App,
    files::{Pace, Told},
};

pub async fn follow(app: &App) -> Infallible {
    let mut snapshots = app.klippy().watch();
    let mut last = None;

    loop {
        let told = snapshots
            .wait_for(|snapshot| Told::by(snapshot) != last)
            .await
            .map(|snapshot| Told::by(&snapshot));

        let Ok(told) = told else {
            pending::<()>().await;
            continue;
        };

        if let Some(told) = told.clone() {
            serve(app, told).await;
        }

        last = told;
    }
}

async fn serve(app: &App, told: Told) {
    let serving = app.clone();

    let served = app
        .files()
        .run(Pace::Quick, move |_| {
            Ok(serving.files().follow_klipper(&told))
        })
        .await;

    let Ok((to_remember, appeared)) = served else {
        return;
    };

    for root in appeared {
        tell_of(app, &root).await;
    }

    if let Some(places) = to_remember
        && let Err(error) = app.store().write(move |store| places.remember(store)).await
    {
        tracing::warn!(%error, "klipper's folders will not be remembered");
    }
}

async fn tell_of(app: &App, root: &Root) {
    tracing::info!(
        root = root.name(),
        folder = %root.folder().display(),
        "serving files"
    );

    announce_root(app, root.name()).await;
}
