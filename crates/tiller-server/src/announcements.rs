use std::{convert::Infallible, time::SystemTime};

use tiller_klippy::KlippyEvent;
use tiller_protocol::{KlippyState, Notification};
use tokio::task::yield_now;

use crate::App;

pub async fn announce(app: &App) -> Infallible {
    let mut events = app.klippy().events();
    let mut announced = state_now(app);

    loop {
        let state = match events.next().await {
            Ok(KlippyEvent::Output { line }) => {
                app.data_store()
                    .console
                    .lock()
                    .response(&line, SystemTime::now());
                app.notify(&Notification::GcodeResponse { line });
                let_the_writers_catch_up().await;
                continue;
            }

            Ok(KlippyEvent::State { state, reason }) => {
                tracing::info!(?state, reason, "klipper changed its state");
                state
            }

            Err(error) => {
                tracing::warn!(%error, "klipper was not heard");
                state_now(app)
            }
        };

        if state == announced {
            continue;
        }

        announced = state;

        if let Some(notification) = notification_of(state) {
            app.notify(&notification);
        }
    }
}

async fn let_the_writers_catch_up() {
    yield_now().await;
}

fn state_now(app: &App) -> KlippyState {
    app.klippy().read(|snapshot| snapshot.state)
}

fn notification_of(state: KlippyState) -> Option<Notification> {
    match state {
        KlippyState::Ready => Some(Notification::KlippyReady),
        KlippyState::Shutdown => Some(Notification::KlippyShutdown),
        KlippyState::Disconnected => Some(Notification::KlippyDisconnected),
        KlippyState::Startup | KlippyState::Error => None,
    }
}
