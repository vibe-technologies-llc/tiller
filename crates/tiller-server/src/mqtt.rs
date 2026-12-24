mod api;
mod error;
mod from_macros;
mod hearing;
mod home_assistant;
mod line;
mod link;
mod payload;
mod status;
mod topics;

use std::{convert::Infallible, future::pending, sync::Arc, time::Duration};

use parking_lot::Mutex;
use tiller_config::{MqttQos, MqttSection};
use tokio::{
    sync::{Semaphore, watch},
    task::JoinSet,
    time::timeout,
};

pub use self::error::MqttError;
use self::{hearing::Ears, topics::Topics};
pub(crate) use self::{
    hearing::{Hearing, Message},
    line::{Line, Sending},
    payload::{as_bytes, as_value},
};
use crate::{App, Limits, WayOut};

pub(crate) struct Mqtt {
    section: Option<MqttSection>,
    way_out: WayOut,
    ears: Arc<Ears>,
    line: watch::Sender<Option<Line>>,
    trouble: Mutex<Option<String>>,
    waits: Semaphore,
}

impl Mqtt {
    pub fn new(section: Option<MqttSection>, way_out: WayOut, limits: &Limits) -> Self {
        Self {
            section,
            way_out,
            ears: Arc::default(),
            line: watch::Sender::default(),
            trouble: Mutex::default(),
            waits: Semaphore::new(limits.mqtt.waits),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.section.is_some()
    }

    pub fn default_qos(&self) -> MqttQos {
        self.section
            .as_ref()
            .map_or_default(|section| section.default_qos)
    }

    pub fn line(&self) -> Result<Line, MqttError> {
        self.line.borrow().clone().ok_or(MqttError::NotConnected)
    }

    pub fn watch_the_line(&self) -> watch::Receiver<Option<Line>> {
        self.line.subscribe()
    }

    pub fn hear(
        &self,
        topic: &str,
        qos: MqttQos,
        hears: impl Fn(&Message) + Send + Sync + 'static,
    ) -> Hearing {
        self.ears.hear(topic, qos, hears)
    }

    pub async fn hear_once(
        &self,
        topic: &str,
        qos: MqttQos,
        within: Duration,
    ) -> Result<Message, MqttError> {
        let _place = self
            .waits
            .try_acquire()
            .map_err(|_| MqttError::TooManyWait)?;
        let (sender, mut receiver) = watch::channel(None);
        let _hearing = self.ears.hear(topic, qos, move |message| {
            sender.send_if_modified(|heard| {
                let is_first = heard.is_none();

                if is_first {
                    *heard = Some(message.clone());
                }

                is_first
            });
        });

        let heard = timeout(within, receiver.wait_for(Option::is_some)).await;

        heard
            .ok()
            .and_then(|heard| heard.ok()?.clone())
            .ok_or(MqttError::HeardNothing)
    }

    pub fn warnings(&self, app: &App) -> impl Iterator<Item = String> {
        let broker = self
            .trouble
            .lock()
            .as_ref()
            .map(|why| format!("The MQTT broker is not reached: {why}"));

        let nobody = self
            .section
            .as_ref()
            .and_then(|section| section.api.as_ref()?.user.as_deref())
            .filter(|name| !app.access().has_user(name))
            .map(|name| {
                format!(
                    "`api_user` in [mqtt] is \"{name}\", who has no account here, so nothing is \
                     done for the broker"
                )
            });

        broker.into_iter().chain(nobody)
    }
}

pub async fn run(app: &App) -> Infallible {
    match &app.mqtt().section {
        Some(section) => talk_to_the_broker(app, section).await,
        None => pending().await,
    }
}

async fn talk_to_the_broker(app: &App, section: &MqttSection) -> Infallible {
    let topics = Topics::of(app, section).await;
    let mut link = JoinSet::new();

    link.spawn(link::keep(app.clone(), section.clone(), topics.clone()));

    tokio::select! {
        _ = link.join_next() => pending().await,
        never = status::tell(app, section, &topics) => never,
        never = from_macros::publish(app, section, &topics) => never,
        never = Box::pin(home_assistant::tell(app, section, &topics)) => never,
    }
}
