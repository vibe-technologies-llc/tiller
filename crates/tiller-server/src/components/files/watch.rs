use std::convert::Infallible;

use tiller_files::{Noticed, Watching};
use tiller_protocol::calls::files::FileChange;
use tokio::sync::mpsc::{Receiver, Sender, channel};

use super::{announce::announce, metadata::follow};
use crate::{App, files::Pace};

const CHANGES_WAITING_TO_BE_FOLLOWED: usize = 256;

pub async fn watch(app: &App) -> Infallible {
    let sweeping = app.clone();
    let (tell, changes) = channel(CHANGES_WAITING_TO_BE_FOLLOWED);

    let started = app
        .files()
        .run(Pace::Quick, move |_| {
            sweeping.files().sweep();

            Ok(start(&sweeping, tell))
        })
        .await;

    let _watching = started.ok().flatten();

    app.gcodes().look_over();

    follow_all(app, changes).await
}

fn start(app: &App, tell: Sender<FileChange>) -> Option<Watching> {
    let listeners = app.clone();

    let started = app
        .files()
        .all()
        .watch(app.limits().watch, move |noticed| match noticed {
            Noticed::Changed(change) => {
                let _nobody_follows_while_stopping =
                    tell.blocking_send(announce(&listeners, change));
            }

            Noticed::WentBlind(error) => listeners.files().warn(&error),
        });

    started.inspect_err(|error| app.files().warn(error)).ok()
}

async fn follow_all(app: &App, mut changes: Receiver<FileChange>) -> Infallible {
    while let Some(change) = changes.recv().await {
        follow(app, &change).await;
    }

    std::future::pending().await
}
