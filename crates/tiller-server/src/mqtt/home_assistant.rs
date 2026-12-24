mod discovery;
mod printer;

use std::{convert::Infallible, future::pending, time::Duration};

use bytes::Bytes;
use serde_json::{Map, Value};
use tiller_config::{MqttQos, MqttSection, MqttTopic};
use tokio::time::{Instant, sleep_until};

use self::{
    discovery::{Device, Thermometer},
    printer::{Facts, objects_shown, word_in},
};
use super::{Line, MqttError, Sending, status::next_line, topics::Topics};
use crate::{
    App, beacon::identity_of, cameras::address::is_ours, notices::where_it_is_at_home, webcams,
};

const KEPT_CONFIGURATION_ARRIVES_WITHIN: Duration = Duration::from_secs(2);

pub async fn tell(app: &App, section: &MqttSection, topics: &Topics) -> Infallible {
    match &section.home_assistant {
        Some(prefix) => tell_at(app, section, topics, prefix).await,
        None => pending().await,
    }
}

async fn tell_at(
    app: &App,
    section: &MqttSection,
    topics: &Topics,
    prefix: &MqttTopic,
) -> Infallible {
    let mut lines = app.mqtt().watch_the_line();
    let identity = identity_of(app, app.config().server.port).await;

    loop {
        let line = next_line(&mut lines).await;

        let teller = Teller {
            app,
            line: &line,
            qos: section.default_qos,
            configuration: configuration_topic(prefix, &identity.uuid.simple().to_string()),
            device: Device {
                id: identity.uuid.simple().to_string(),
                name: topics.instance().to_owned(),
                availability: topics.server_status(),
                state: topics.printer_in_short(),
                picture: topics.below_the_instance("tiller/camera"),
            },
        };

        tokio::select! {
            _ = lines.changed() => {}
            error = teller.follow() => {
                tracing::debug!(%error, "Home Assistant is told nothing more");

                let _is_another = lines.changed().await;
            }
        }
    }
}

fn configuration_topic(prefix: &MqttTopic, id: &str) -> String {
    format!("{prefix}/device/tiller_{id}/config")
}

#[derive(Clone, Debug)]
struct Announced {
    thermometers: Vec<Thermometer>,
    camera: Option<String>,
}

impl Announced {
    fn offers_the_same_as(&self, other: &Self) -> bool {
        self.thermometers == other.thermometers && self.camera.is_some() == other.camera.is_some()
    }
}

struct Teller<'a> {
    app: &'a App,
    line: &'a Line,
    qos: MqttQos,
    configuration: String,
    device: Device,
}

impl Teller<'_> {
    async fn follow(&self) -> MqttError {
        match self.keep_telling().await {
            Ok(never) => match never {},
            Err(error) => error,
        }
    }

    async fn keep_telling(&self) -> Result<Infallible, MqttError> {
        let every = self.app.limits().mqtt.home_assistant_told_every;
        let firmware = self.app.firmware();

        let mut snapshots = firmware.watch();
        let mut known = self.what_is_kept().await;
        let mut announced = None::<Announced>;
        let mut facts = Facts::default();
        let mut told = Value::Null;
        let mut told_at = Instant::now();
        let mut state = "";
        let mut hold = firmware.hold(objects_shown(&[]));

        loop {
            snapshots.mark_unchanged();

            let camera = match &announced {
                Some(announced) if firmware.read(word_in) == state => announced.camera.clone(),
                _ => self.camera_address().await,
            };
            let thermometers = match firmware.read(Thermometer::all_in) {
                Some(thermometers) => Some(thermometers),
                None if known.is_empty() => Some(Vec::new()),
                None => announced.as_ref().map(|told| told.thermometers.clone()),
            };

            if let Some(thermometers) = thermometers {
                let present = Announced {
                    thermometers,
                    camera,
                };

                if !announced
                    .as_ref()
                    .is_some_and(|told| told.offers_the_same_as(&present))
                {
                    hold = firmware.hold(objects_shown(&present.thermometers));
                    known = self.announce(&present, &known).await?;
                    told = Value::Null;
                }

                announced = Some(present);
            }

            facts.learn(self.app).await;

            let thermometers = announced
                .as_ref()
                .map_or(&[][..], |announced| &announced.thermometers);
            let now = self.app.host().now().unix;

            let printer = firmware.read(|snapshot| facts.shown(snapshot, thermometers, now));
            let is_new = state != printer.state;

            if is_new {
                state = printer.state;
                self.show_the_camera(announced.as_ref()).await?;
            }

            if is_new || told.is_null() || told_at.elapsed() >= every {
                let shown = printer.as_json();

                if shown != told {
                    self.say(&self.device.state, shown.to_string()).await?;
                    told = shown;
                }

                told_at = Instant::now();
            }

            tokio::select! {
                _ = snapshots.changed() => {}
                () = sleep_until(told_at + every) => {}
            }

            let _is_still_held = &hold;
        }
    }

    async fn what_is_kept(&self) -> Map<String, Value> {
        let kept = self
            .app
            .mqtt()
            .hear_once(
                &self.configuration,
                self.qos,
                KEPT_CONFIGURATION_ARRIVES_WITHIN,
            )
            .await;

        kept.ok()
            .and_then(|kept| serde_json::from_slice(&kept.payload).ok())
            .map_or_default(|kept| discovery::components_of(&kept))
    }

    async fn announce(
        &self,
        announced: &Announced,
        known: &Map<String, Value>,
    ) -> Result<Map<String, Value>, MqttError> {
        let present = self
            .device
            .configuration(&announced.thermometers, announced.camera.is_some());

        if let Some(farewell) = discovery::without_what_is_gone(&present, known) {
            self.say(&self.configuration, farewell.to_string()).await?;
        }

        self.say(&self.configuration, present.to_string()).await?;

        Ok(discovery::components_of(&present))
    }

    async fn show_the_camera(&self, announced: Option<&Announced>) -> Result<(), MqttError> {
        match announced.and_then(|announced| announced.camera.clone()) {
            Some(address) => self.say(&self.device.picture, address).await,
            None => Ok(()),
        }
    }

    async fn camera_address(&self) -> Option<String> {
        if self.app.access().needs_a_login() {
            return None;
        }

        let known = webcams::all(self.app).await.ok()?;
        let camera = known.iter().find(|webcam| {
            webcam.enabled && is_ours(&webcam.stream_url) && !webcam.snapshot_url.is_empty()
        })?;

        let here = where_it_is_at_home(self.app).await?;

        Some(format!("{here}{}", camera.snapshot_url))
    }

    async fn say(&self, topic: &str, payload: String) -> Result<(), MqttError> {
        self.line
            .publish(Sending {
                topic,
                payload: Bytes::from(payload),
                qos: self.qos,
                is_retained: true,
            })
            .await
    }
}
