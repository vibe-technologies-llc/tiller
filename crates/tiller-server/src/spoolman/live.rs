use std::convert::Infallible;

use futures_util::{SinkExt as _, StreamExt as _};
use serde::Deserialize;
use tokio::time::{Instant, interval, sleep};
use tokio_tungstenite::tungstenite::{Bytes, Message};

use super::{
    Spoolman, forget,
    server::{LiveConnection, Spool},
    trouble::Trouble,
};
use crate::App;

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    resource: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    id: i64,
}

fn deleted_spool_in(text: &str) -> Option<i64> {
    let event: Event = serde_json::from_str(text).ok()?;

    (event.kind == "deleted" && event.resource == "spool").then_some(event.payload.id)
}

pub async fn stay_connected(app: &App, spoolman: &Spoolman) -> Infallible {
    let mut trouble = Trouble::of("spoolman is not connected");

    loop {
        match spoolman.server.listen().await {
            Ok(connection) => {
                trouble.is_over();
                tracing::info!("connected to spoolman");
                spoolman.is_now_connected(app, true);
                look_at_the_active_spool(app, spoolman).await;
                listen(app, spoolman, connection).await;
                spoolman.is_now_connected(app, false);
                tracing::info!("the connection to spoolman is gone");
            }

            Err(error) => trouble.tell(&error),
        }

        sleep(app.limits().spoolman_again_after).await;
    }
}

async fn look_at_the_active_spool(app: &App, spoolman: &Spoolman) {
    let Some(spool) = spoolman.active() else {
        return;
    };

    match spoolman.server.look_at(spool).await {
        Ok(Spool::Has { .. }) => {}
        Ok(Spool::IsGone) => forget(app, spoolman, spool),
        Err(error) => tracing::warn!(%error, spool, "the active spool was not looked at"),
    }
}

async fn listen(app: &App, spoolman: &Spoolman, mut connection: LiveConnection) {
    let mut pings = interval(app.limits().ping_every);
    let mut heard_at = Instant::now();

    loop {
        tokio::select! {
            message = connection.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    if let Some(spool) = deleted_spool_in(&text) {
                        forget(app, spoolman, spool);
                    }
                }

                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },

            _ = pings.tick() => {
                let is_silent = heard_at.elapsed() > app.limits().silence;

                if is_silent || connection.send(Message::Ping(Bytes::new())).await.is_err() {
                    return;
                }

                continue;
            }
        }

        heard_at = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_deleted_spool_is_one() {
        let event = |kind: &str, resource: &str| {
            format!(
                r#"{{"type":"{kind}","resource":"{resource}","date":"2026-01-01T00:00:00Z","payload":{{"id":3}}}}"#
            )
        };

        assert_eq!(deleted_spool_in(&event("deleted", "spool")), Some(3));
        assert_eq!(deleted_spool_in(&event("updated", "spool")), None);
        assert_eq!(deleted_spool_in(&event("deleted", "filament")), None);
        assert_eq!(deleted_spool_in(r#"{"status":"healthy"}"#), None);
    }
}
