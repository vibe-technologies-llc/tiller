use std::convert::Infallible;

use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_config::{MqttQos, MqttSection, MqttTopic};

use super::{Sending, as_bytes, topics::Topics};
use crate::{ApiError, App, offered::OfferedToMacros, params};

const PUBLISH: &str = "publish_mqtt_topic";

#[derive(Deserialize)]
struct Asked {
    topic: MqttTopic,
    #[serde(default)]
    payload: Value,
    #[serde(default)]
    qos: Option<MqttQos>,
    #[serde(default)]
    retain: bool,
    #[serde(default)]
    use_prefix: bool,
}

pub async fn publish(app: &App, section: &MqttSection, topics: &Topics) -> Infallible {
    let mut publish = OfferedToMacros::named(app, PUBLISH);

    loop {
        let asked = publish.is_called_with().await;

        if let Err(error) = pass_on(app, section, topics, asked).await {
            app.tell_console(format!("!! nothing was sent to the MQTT broker: {error}"));
        }
    }
}

async fn pass_on(
    app: &App,
    section: &MqttSection,
    topics: &Topics,
    asked: Map<String, Value>,
) -> Result<(), ApiError> {
    let asked = params::read::<Asked>(asked)?;
    let topic = if asked.use_prefix {
        topics.below_the_instance(asked.topic.as_str())
    } else {
        asked.topic.to_string()
    };

    app.mqtt()
        .line()?
        .deliver(
            Sending {
                topic: &topic,
                payload: as_bytes(&asked.payload),
                qos: asked.qos.unwrap_or(section.default_qos),
                is_retained: asked.retain,
            },
            app.limits().mqtt.answer,
        )
        .await?;

    Ok(())
}
