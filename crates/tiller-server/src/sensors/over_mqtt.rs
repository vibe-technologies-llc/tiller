use std::{sync::Arc, time::Duration};

use tiller_config::MqttSensor;
use tokio::{
    sync::{Mutex, mpsc},
    time::timeout,
};

use crate::{
    MqttError,
    mqtt::{Hearing, Message, Mqtt},
};

const WAITING_MESSAGES: usize = 64;

pub struct OverMqtt {
    mqtt: Arc<Mqtt>,
    messages: Mutex<mpsc::Receiver<Message>>,
    _hearing: Hearing,
}

impl OverMqtt {
    pub fn new(mqtt: &Arc<Mqtt>, sensor: &MqttSensor) -> Self {
        let qos = sensor.qos.unwrap_or_else(|| mqtt.default_qos());
        let (sender, messages) = mpsc::channel(WAITING_MESSAGES);

        let hearing = mqtt.hear(sensor.topic.as_str(), qos, move |message| {
            let _is_dropped_without_room = sender.try_send(message.clone());
        });

        Self {
            mqtt: Arc::clone(mqtt),
            messages: Mutex::new(messages),
            _hearing: hearing,
        }
    }

    pub async fn next(&self, look_at_the_broker_every: Duration) -> Result<Message, MqttError> {
        let mut messages = self.messages.lock().await;

        loop {
            if let Ok(Some(message)) = timeout(look_at_the_broker_every, messages.recv()).await {
                return Ok(message);
            }

            self.mqtt.line()?;
        }
    }
}
