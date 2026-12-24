use std::{convert::Infallible, future::pending};

use bytes::Bytes;
use serde_json::{Value, json};
use tiller_config::MqttSection;
use tiller_protocol::calls::printer::{ObjectSelection, ObjectStatus};
use tokio::{sync::watch, time::sleep};

use super::{Line, MqttError, Sending, topics::Topics};
use crate::App;

pub async fn tell(app: &App, section: &MqttSection, topics: &Topics) -> Infallible {
    let mut lines = app.mqtt().watch_the_line();

    let selection = section
        .status_objects
        .iter()
        .map(|object| (object.name.clone(), object.fields.clone()))
        .collect::<ObjectSelection>();

    loop {
        let line = next_line(&mut lines).await;

        if selection.is_empty() {
            let _is_another = lines.changed().await;

            continue;
        }

        let teller = Teller {
            line: &line,
            section,
            topics,
        };

        tokio::select! {
            _ = lines.changed() => {}
            _never_ends_by_itself = teller.follow(app, selection.clone()) => {
                let _is_another = lines.changed().await;
            }
        }
    }
}

pub async fn next_line(lines: &mut watch::Receiver<Option<Line>>) -> Line {
    loop {
        if let Some(line) = lines.borrow_and_update().clone() {
            return line;
        }

        if lines.changed().await.is_err() {
            pending::<()>().await;
        }
    }
}

struct Teller<'a> {
    line: &'a Line,
    section: &'a MqttSection,
    topics: &'a Topics,
}

impl Teller<'_> {
    async fn follow(&self, app: &App, selection: ObjectSelection) -> MqttError {
        let mut subscription = app.firmware().subscribe(selection).await;

        let mut status = subscription.initial().clone();

        loop {
            if let Err(error) = self.say(&status).await {
                return error;
            }

            if let Some(interval) = self.section.status_interval {
                sleep(interval).await;
            }

            status = subscription.next().await;
        }
    }

    async fn say(&self, status: &ObjectStatus) -> Result<(), MqttError> {
        let eventtime = status.eventtime;

        if status.status.is_empty() {
            return Ok(());
        }

        if !self.section.publish_split_status {
            let whole = json!({"eventtime": eventtime, "status": status.status});

            return self
                .publish(&self.topics.klipper_status(), &whole, false)
                .await;
        }

        for object in status.status.names() {
            let fields = status.status.raw(object).and_then(Value::as_object);

            for (field, value) in fields.into_iter().flatten() {
                let topic = self.topics.klipper_state(object, field);
                let value = json!({"eventtime": eventtime, "value": value});

                self.publish(&topic, &value, true).await?;
            }
        }

        Ok(())
    }

    async fn publish(
        &self,
        topic: &str,
        payload: &Value,
        is_retained: bool,
    ) -> Result<(), MqttError> {
        let published = self
            .line
            .publish(Sending {
                topic,
                payload: Bytes::from(payload.to_string()),
                qos: self.section.default_qos,
                is_retained,
            })
            .await;

        match published {
            Err(MqttError::TooLarge { largest }) => {
                tracing::warn!(topic, largest, "a status is too large for the MQTT broker");
                Ok(())
            }

            other => other,
        }
    }
}
