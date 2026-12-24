use std::time::Duration;

use tiller_protocol::KlippyState;
use tokio::time::{Instant, sleep, timeout};

use super::{klippers_beside_ours, refuse_if_one_prints};
use crate::App;

const A_START_IS_SEEN_WITHIN: Duration = Duration::from_millis(250);

pub(crate) async fn until_klipper_is_met(app: &App) {
    let mut snapshots = app.firmware().watch();

    let met = snapshots.wait_for(|snapshot| snapshot.state != KlippyState::Disconnected);

    if timeout(app.limits().klipper_met_within, met).await.is_err() {
        tracing::debug!("klipper is not there yet");
    }
}

pub(crate) async fn until_nothing_prints(app: &App) {
    let mut snapshots = app.firmware().watch();
    let mut let_go = app.print().watch_what_is_let_go();

    loop {
        while app.print().current().is_some() {
            tokio::select! {
                _ = snapshots.changed() => {}
                _ = let_go.changed() => {}
            }
        }

        if prints_nothing(app).await {
            return;
        }

        sleep(app.limits().look_for_a_print_beside_every).await;
    }
}

pub(crate) async fn prints_nothing(app: &App) -> bool {
    app.print().current().is_none()
        && app.print().refuse_if_on().await.is_ok()
        && nothing_prints_beside(app).await
}

async fn nothing_prints_beside(app: &App) -> bool {
    match klippers_beside_ours(app).await {
        Ok(klippers) => refuse_if_one_prints(app, &klippers).await.is_ok(),
        Err(_) => true,
    }
}

pub(crate) async fn until_a_print_begins(app: &App) {
    let every = app.limits().look_for_a_print_beside_every;
    let mut snapshots = app.firmware().watch();
    let mut look_beside_at = Instant::now() + every;

    while app.print().current().is_none() {
        tokio::select! {
            _ = snapshots.changed() => {}
            () = sleep(A_START_IS_SEEN_WITHIN) => {}
        }

        if look_beside_at <= Instant::now() {
            if !nothing_prints_beside(app).await {
                return;
            }

            look_beside_at = Instant::now() + every;
        }
    }
}
