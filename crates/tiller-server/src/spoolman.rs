mod error;
mod keep;
mod ledger;
mod live;
mod proxy;
mod report;
mod server;
mod trouble;

use std::{collections::BTreeMap, convert::Infallible, future::pending, time::Duration};

use parking_lot::Mutex;
use serde_json::{Map, Value};
use tiller_config::SpoolmanSection;
use tiller_firmware::{Firmware, Hold};
use tiller_protocol::{
    Notification,
    calls::spoolman::{ActiveSpool, SpoolmanConnection, SpoolmanStatus},
};
use tiller_store::SpoolUse;
use tokio::sync::{Notify, Semaphore, watch};

pub use self::{
    error::{SpoolmanError, SpoolmanTrouble},
    keep::keep_at_the_end,
};
use self::{
    keep::{keep_saved, save},
    ledger::{EXTRUDER, Ledger, Movement, POSITION, TOOLHEAD},
    server::SpoolmanServer,
};
use crate::{ApiError, App, Limits, WayOut, offered::OfferedToMacros};

const FOR_MACROS: &str = "spoolman_set_active_spool";
const SPOOL_ID: &str = "spool_id";

pub struct Spoolman {
    server: SpoolmanServer,
    report_every: Duration,
    ledger: Mutex<Ledger>,
    on_disk: Mutex<Option<SpoolUse>>,
    is_to_be_saved: Notify,
    connected: watch::Sender<bool>,
    active: watch::Sender<Option<i64>>,
    turns: Semaphore,
    largest_request: usize,
    _hold: Hold,
}

impl Spoolman {
    pub fn new(
        section: &SpoolmanSection,
        before: SpoolUse,
        way_out: WayOut,
        firmware: &dyn Firmware,
        limits: &Limits,
    ) -> Self {
        let fields = [POSITION, EXTRUDER].map(str::to_owned).to_vec();

        Self {
            server: SpoolmanServer::new(&section.server, way_out, limits),
            report_every: section.sync_rate.get(),
            active: watch::Sender::new(before.active),
            on_disk: Mutex::new(Some(before.clone())),
            ledger: Mutex::new(Ledger::kept(before)),
            is_to_be_saved: Notify::new(),
            connected: watch::Sender::new(false),
            turns: Semaphore::new(limits.spoolman_requests),
            largest_request: limits.spoolman_request_bytes,
            _hold: firmware.hold(BTreeMap::from([(TOOLHEAD.to_owned(), Some(fields))])),
        }
    }

    pub fn active(&self) -> Option<i64> {
        self.ledger.lock().active()
    }

    pub fn watch_active(&self) -> watch::Receiver<Option<i64>> {
        self.active.subscribe()
    }

    pub fn status(&self) -> SpoolmanStatus {
        let ledger = self.ledger.lock();

        SpoolmanStatus {
            spoolman_connected: self.is_connected(),
            pending_reports: ledger.pending(),
            spool_id: ledger.active(),
        }
    }

    fn is_connected(&self) -> bool {
        *self.connected.borrow()
    }

    fn is_now_connected(&self, app: &App, spoolman_connected: bool) {
        self.connected.send_replace(spoolman_connected);
        app.notify(&Notification::SpoolmanStatusChanged {
            now: SpoolmanConnection { spoolman_connected },
        });
    }

    fn follow(&self, app: &App) {
        let mut ledger = self.ledger.lock();

        follow(app, &mut ledger);
    }

    fn change(&self, app: &App, change: impl FnOnce(&mut Ledger) -> bool) -> bool {
        let mut ledger = self.ledger.lock();

        follow(app, &mut ledger);

        let is_another = change(&mut ledger);
        let spool_id = ledger.active();

        self.is_to_be_saved.notify_one();

        if is_another {
            tracing::info!(?spool_id, "another spool is active");
            self.active.send_replace(spool_id);
            app.notify(&Notification::ActiveSpoolSet {
                now: ActiveSpool { spool_id },
            });
        }

        is_another
    }
}

fn follow(app: &App, ledger: &mut Ledger) {
    let (before, now) = app.firmware().read(|snapshot| {
        let before = snapshot
            .before_the_link_went
            .as_deref()
            .and_then(Movement::shown_by);

        (before, Movement::shown_by(snapshot))
    });

    if before.is_some() {
        ledger.follow(before.as_ref());
    }

    ledger.follow(now.as_ref());
}

pub async fn activate(
    app: &App,
    spoolman: &Spoolman,
    spool: Option<i64>,
) -> Result<ActiveSpool, ApiError> {
    spoolman.change(app, |ledger| ledger.activate(spool));
    save(app, spoolman).await?;

    Ok(ActiveSpool {
        spool_id: spoolman.active(),
    })
}

fn forget(app: &App, spoolman: &Spoolman, spool: i64) {
    let was_active = spoolman.change(app, |ledger| ledger.forget(spool));

    tracing::info!(spool, was_active, "a spool is not in spoolman any more");

    if was_active {
        app.tell_console(format!(
            "!! Spool {spool} is not in Spoolman any more, so no spool is active"
        ));
    }
}

pub async fn run(app: &App) -> Infallible {
    match app.spoolman() {
        Some(spoolman) => run_with(app, spoolman).await,
        None => pending().await,
    }
}

async fn run_with(app: &App, spoolman: &Spoolman) -> Infallible {
    tokio::select! {
        never = follow_the_extruder(app, spoolman) => never,
        never = live::stay_connected(app, spoolman) => never,
        never = report::report(app, spoolman) => never,
        never = keep_saved(app, spoolman) => never,
        never = do_as_macros_say(app, spoolman) => never,
    }
}

async fn follow_the_extruder(app: &App, spoolman: &Spoolman) -> Infallible {
    let mut snapshots = app.firmware().watch();

    loop {
        snapshots.mark_unchanged();
        spoolman.follow(app);

        if snapshots.changed().await.is_err() {
            pending::<()>().await;
        }
    }
}

async fn do_as_macros_say(app: &App, spoolman: &Spoolman) -> Infallible {
    let mut called = OfferedToMacros::named(app, FOR_MACROS);

    loop {
        let arguments = called.is_called_with().await;

        match spool_in(&arguments) {
            Some(ActiveSpool { spool_id }) => {
                spoolman.change(app, |ledger| ledger.activate(spool_id));
            }

            None => app.tell_console(format!(
                "!! {FOR_MACROS} needs a {SPOOL_ID}, the number of a spool or None. The active \
                 spool stays"
            )),
        }
    }
}

fn spool_in(arguments: &Map<String, Value>) -> Option<ActiveSpool> {
    let spool_id = match arguments.get(SPOOL_ID)? {
        Value::Null => None,
        Value::Number(number) => Some(number.as_i64()?),
        Value::String(text) => Some(text.trim().parse().ok()?),
        _ => return None,
    };

    Some(ActiveSpool { spool_id })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn said(arguments: &Value) -> Option<ActiveSpool> {
        spool_in(arguments.as_object().unwrap())
    }

    #[test]
    fn a_macro_names_a_spool_or_none_and_nothing_else_takes_the_spool_away() {
        let active = |spool_id| Some(ActiveSpool { spool_id });

        assert_eq!(said(&json!({"spool_id": 3})), active(Some(3)));
        assert_eq!(said(&json!({"spool_id": "3"})), active(Some(3)));
        assert_eq!(said(&json!({"spool_id": null})), active(None));

        for unfit in [
            json!({}),
            json!({"spool_id": "PLA"}),
            json!({"spool_id": 1.5}),
        ] {
            assert_eq!(said(&unfit), None);
        }
    }
}
