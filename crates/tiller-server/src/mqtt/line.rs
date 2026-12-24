use std::time::{Duration, SystemTime};

use bytes::Bytes;
use rumqttc::{AsyncClient, PublishOptions, QoS};
use tiller_config::MqttQos;
use tokio::time::timeout;

use super::MqttError;

const ROOM_FOR_THE_HEADER: usize = 16;

#[derive(Clone)]
pub(crate) struct Line {
    pub number: u64,
    pub since: SystemTime,
    pub(super) client: AsyncClient,
    pub(super) largest: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct Sending<'a> {
    pub topic: &'a str,
    pub payload: Bytes,
    pub qos: MqttQos,
    pub is_retained: bool,
}

impl Sending<'_> {
    fn options(&self) -> PublishOptions {
        PublishOptions::new(quality(self.qos)).retain(self.is_retained)
    }
}

impl Line {
    pub async fn publish(&self, sending: Sending<'_>) -> Result<(), MqttError> {
        self.refuse_if_too_large(&sending)?;

        let options = sending.options();

        self.client
            .publish(sending.topic, sending.payload, options)
            .await
            .map_err(|_| MqttError::NotConnected)
    }

    pub async fn deliver(&self, sending: Sending<'_>, within: Duration) -> Result<(), MqttError> {
        self.refuse_if_too_large(&sending)?;

        let options = sending.options();
        let delivered = async {
            self.client
                .publish_tracked(sending.topic, sending.payload, options)
                .await
                .map_err(|_| MqttError::NotConnected)?
                .wait_completion_async()
                .await
                .map_err(|_| MqttError::NotConnected)
        };

        timeout(within, delivered)
            .await
            .map_err(|_| MqttError::PublishTookTooLong)?
    }

    fn refuse_if_too_large(&self, sending: &Sending<'_>) -> Result<(), MqttError> {
        let size = sending.topic.len() + sending.payload.len() + ROOM_FOR_THE_HEADER;

        if size > self.largest {
            Err(MqttError::TooLarge {
                largest: self.largest,
            })
        } else {
            Ok(())
        }
    }
}

pub(super) fn quality(qos: MqttQos) -> QoS {
    match qos {
        MqttQos::AtMostOnce => QoS::AtMostOnce,
        MqttQos::AtLeastOnce => QoS::AtLeastOnce,
        MqttQos::ExactlyOnce => QoS::ExactlyOnce,
    }
}
