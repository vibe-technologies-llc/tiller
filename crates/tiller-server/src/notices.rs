mod address;
mod courier;
mod delivery;
mod error;
mod first_layer;
mod form;
mod happening;
mod notice;
mod picture;
mod receiver;
mod services;
mod stored;
mod watcher;

use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use jiff::{Timestamp, tz::TimeZone};
use tiller_protocol::calls::notices::{AddReceiver, ChangeReceiver, TimeOfDay};
use tiller_store::Store;
use tokio::sync::watch;

use self::{
    address::Address,
    delivery::{Outbox, Told},
};
pub use self::{
    delivery::{run as deliver, try_once},
    error::{DeliveryError, NoticeError},
    happening::{Happening, WhyPaused},
    receiver::Receiver,
    services::{Service, Wanted},
    stored::{NAMESPACE, keep_what_was_told, key_of, receivers, what_was_told},
    watcher::{Interest, Kept, Outcome, Patience, Seen, Shown, Watcher},
};
use crate::{ApiError, App, way_out::Origin};

type Receivers = Arc<Vec<Receiver>>;

pub struct Notices {
    receivers: watch::Sender<Receivers>,
    outbox: Outbox,
}

impl Notices {
    pub fn open(store: &Store) -> Self {
        Self {
            receivers: watch::Sender::new(Arc::new(stored::receivers(store))),
            outbox: Outbox::default(),
        }
    }

    pub fn follow_a_restore(&self, store: &Store) {
        self.receivers
            .send_replace(Arc::new(stored::receivers(store)));
    }

    pub fn all(&self) -> Receivers {
        self.receivers.borrow().clone()
    }

    pub fn watch(&self) -> watch::Receiver<Receivers> {
        self.receivers.subscribe()
    }

    pub fn find(&self, id: &str) -> Result<Receiver, NoticeError> {
        self.all()
            .iter()
            .find(|receiver| receiver.id == id)
            .cloned()
            .ok_or_else(|| NoticeError::ReceiverUnknown(id.to_owned()))
    }

    fn outbox(&self) -> &Outbox {
        &self.outbox
    }
}

pub async fn add(app: &App, asked: AddReceiver) -> Result<Receiver, ApiError> {
    let now = app.host().now().unix;
    let limit = app.limits().notice_receivers;
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let mut all = shared.notices().all().to_vec();

            if all.len() >= limit {
                return Err(NoticeError::TooManyReceivers { limit }.into());
            }

            let added = Receiver::add(asked, &all, now)?;

            stored::save(store, &added)?;
            all.push(added.clone());
            shared.notices().receivers.send_replace(Arc::new(all));

            Ok(added)
        })
        .await
}

pub async fn change(app: &App, asked: ChangeReceiver) -> Result<(Receiver, Receiver), ApiError> {
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let notices = shared.notices();
            let before = notices.find(&asked.id)?;
            let mut all = notices.all().to_vec();

            let changed = before.changed(asked, &all)?;

            stored::save(store, &changed)?;

            for receiver in &mut all {
                if receiver.id == changed.id {
                    *receiver = changed.clone();
                }
            }

            notices.receivers.send_replace(Arc::new(all));

            Ok((before, changed))
        })
        .await
}

pub async fn remove(app: &App, id: String) -> Result<Receiver, ApiError> {
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let notices = shared.notices();
            let removed = notices.find(&id)?;
            let mut all = notices.all().to_vec();

            stored::remove(store, &id)?;
            all.retain(|receiver| receiver.id != id);
            notices.receivers.send_replace(Arc::new(all));

            Ok(removed)
        })
        .await
}

pub fn tell(app: &App, happening: Happening) {
    let notices = app.notices();
    let now = time_of_day(app);

    let told = Arc::new(Told::now(app, happening));

    for receiver in notices.all().iter() {
        if receiver.wants(&told.happening, now) {
            notices
                .outbox
                .add(receiver, told.clone(), app.limits().notices_waiting);
        }
    }
}

pub async fn where_a_press_leads(app: &App) -> Option<String> {
    let config = app.config();

    if let Some(door) = &config.cloudflare {
        return Some(format!("https://{}", door.host.as_str()));
    }

    where_it_is_at_home(app).await
}

pub async fn where_it_is_at_home(app: &App) -> Option<String> {
    let config = app.config();
    let server = &config.server;

    if server.address.is_loopback() {
        return None;
    }

    let address = if server.address.is_unspecified() {
        app.host().way_out().address_at_home().await?
    } else {
        server.address
    };

    Some(
        Origin {
            is_encrypted: false,
            host: address.to_string(),
            port: server.port,
        }
        .to_string(),
    )
}

pub fn origin_of(address: &str) -> Result<Origin, NoticeError> {
    Address::read(address).map(|address| address.origin().clone())
}

fn time_of_day(app: &App) -> TimeOfDay {
    let unix = Duration::try_from_secs_f64(app.host().now().unix).unwrap_or_default();
    let now = Timestamp::try_from(UNIX_EPOCH + unix)
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system());

    TimeOfDay::at(
        now.hour().unsigned_abs().into(),
        now.minute().unsigned_abs().into(),
    )
}
