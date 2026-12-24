use std::{sync::Arc, time::Duration};

use bytes::Bytes;
use serde_json::Value;
use tiller_config::{MqttPowerSection, MqttQos};
use tokio::{
    sync::{Mutex, Notify, watch},
    time::{Instant, timeout_at},
};

use super::{DeviceTrouble, Switch, Switched};
use crate::{
    json_path::at_path,
    mqtt::{Hearing, Line, Message, Mqtt, Sending, as_value},
};

pub struct OverMqtt {
    mqtt: Arc<Mqtt>,
    section: MqttPowerSection,
    qos: MqttQos,
    heard: watch::Receiver<Heard>,
    within: Duration,
    says_something: Arc<Notify>,
    line: Mutex<watch::Receiver<Option<Line>>>,
    _hearing: Hearing,
}

#[derive(Clone, Debug, Default)]
struct Heard {
    latest: Option<Message>,
    live: u64,
}

impl OverMqtt {
    pub fn new(mqtt: &Arc<Mqtt>, section: MqttPowerSection, within: Duration) -> Self {
        let qos = section.qos.unwrap_or_else(|| mqtt.default_qos());
        let (sender, heard) = watch::channel(Heard::default());
        let says_something = Arc::<Notify>::default();
        let is_told = Arc::clone(&says_something);

        let hearing = mqtt.hear(section.state_topic.as_str(), qos, move |message| {
            sender.send_modify(|heard| {
                heard.live += u64::from(!message.is_retained);
                heard.latest = Some(message.clone());
            });
            is_told.notify_one();
        });

        Self {
            mqtt: Arc::clone(mqtt),
            section,
            qos,
            heard,
            within,
            says_something,
            line: Mutex::new(mqtt.watch_the_line()),
            _hearing: hearing,
        }
    }

    pub async fn something_changes(&self) {
        let mut line = self.line.lock().await;

        tokio::select! {
            () = self.says_something.notified() => {}
            _ = line.changed() => {}
        }
    }

    pub async fn look(&self) -> Result<Switch, DeviceTrouble> {
        let line = self.mqtt.line()?;

        if let Some(known) = self.known_over(&line) {
            return self.read(&known.payload);
        }

        let mut heard = self.heard.clone();

        self.query(&line).await?;

        let told = timeout_at(
            Instant::now() + self.section.state_timeout,
            heard.wait_for(|heard| is_over(heard, &line)),
        )
        .await;

        let payload = told
            .ok()
            .and_then(|told| Some(told.ok()?.latest.as_ref()?.payload.clone()))
            .ok_or_else(|| self.silent())?;

        self.read(&payload)
    }

    pub async fn switch(&self, to: Switch) -> Result<Switched, DeviceTrouble> {
        let line = self.mqtt.line()?;
        let payload = match to {
            Switch::On => &self.section.payload_on,
            Switch::Off => &self.section.payload_off,
        };

        let mut heard = self.heard.clone();

        let live_before = heard.borrow_and_update().live;

        line.deliver(
            Sending {
                topic: self.section.command_topic.as_str(),
                payload: Bytes::from(payload.clone()),
                qos: self.qos,
                is_retained: self.section.retain_command_state,
            },
            self.within,
        )
        .await?;

        if self
            .section
            .query
            .as_ref()
            .is_some_and(|query| query.after_command)
        {
            self.query(&line).await?;
        }

        let deadline = Instant::now() + self.section.state_timeout;
        let mut last_heard = live_before;

        loop {
            let news = heard.wait_for(|heard| heard.live > last_heard && is_over(heard, &line));

            let (state, heard_now) = match timeout_at(deadline, news).await {
                Ok(Ok(heard)) => {
                    let payload = heard.latest.as_ref().map(|message| &message.payload);

                    (payload.map(|payload| self.read(payload)), heard.live)
                }

                _ if last_heard == live_before => return Err(self.silent()),
                _ => return Err(DeviceTrouble::DidNotFollow(to)),
            };

            if matches!(state, Some(Ok(state)) if state == to) {
                return Ok(Switched::Now);
            }

            last_heard = heard_now;
        }
    }

    fn known_over(&self, line: &Line) -> Option<Message> {
        let heard = self.heard.borrow();

        is_over(&heard, line)
            .then(|| heard.latest.clone())
            .flatten()
    }

    async fn query(&self, line: &Line) -> Result<(), DeviceTrouble> {
        let Some(query) = &self.section.query else {
            return Ok(());
        };

        line.deliver(
            Sending {
                topic: query.topic.as_str(),
                payload: Bytes::from(query.payload.clone()),
                qos: self.qos,
                is_retained: false,
            },
            self.within,
        )
        .await?;

        Ok(())
    }

    fn silent(&self) -> DeviceTrouble {
        DeviceTrouble::SilentOverMqtt {
            topic: self.section.state_topic.to_string(),
            within: self.section.state_timeout,
        }
    }

    fn read(&self, payload: &[u8]) -> Result<Switch, DeviceTrouble> {
        state_in(payload, &self.section).ok_or(DeviceTrouble::Unreadable)
    }
}

fn is_over(heard: &Heard, line: &Line) -> bool {
    heard
        .latest
        .as_ref()
        .is_some_and(|message| message.line == line.number)
}

fn state_in(payload: &[u8], section: &MqttPowerSection) -> Option<Switch> {
    let word = match &section.status_key {
        None => String::from_utf8_lossy(payload).trim().to_owned(),
        Some(path) => match at_path(&as_value(payload), path)? {
            Value::String(word) => word.trim().to_owned(),
            other => other.to_string(),
        },
    };

    if word == section.payload_on.trim() {
        Some(Switch::On)
    } else if word == section.payload_off.trim() {
        Some(Switch::Off)
    } else {
        Switch::read(&word)
    }
}

#[cfg(test)]
mod tests {
    use tiller_config::MqttTopic;

    use super::*;

    fn section(status_key: Option<&str>) -> MqttPowerSection {
        let topic = |name: &str| MqttTopic::try_from(name.to_owned()).unwrap();

        MqttPowerSection {
            qos: None,
            command_topic: topic("plug/set"),
            payload_on: "0".to_owned(),
            payload_off: "1".to_owned(),
            retain_command_state: false,
            state_topic: topic("plug"),
            state_timeout: Duration::from_secs(2),
            status_key: status_key.map(str::to_owned),
            query: None,
        }
    }

    #[test]
    fn its_own_words_come_before_the_usual_ones() {
        for (payload, key, state) in [
            (&b"0"[..], None, Some(Switch::On)),
            (b"1 ", None, Some(Switch::Off)),
            (b"ON", None, Some(Switch::On)),
            (b"unavailable", None, None),
            (br#"{"state": "OFF"}"#, Some("state"), Some(Switch::Off)),
            (br#"{"relay": [true]}"#, Some("relay.0"), Some(Switch::On)),
            (br#"{"relay": [0]}"#, Some("relay.0"), Some(Switch::On)),
            (br#"{"other": "OFF"}"#, Some("state"), None),
            (b"\xff", None, None),
        ] {
            assert_eq!(
                state_in(payload, &section(key)),
                state,
                "{}",
                String::from_utf8_lossy(payload)
            );
        }
    }
}
