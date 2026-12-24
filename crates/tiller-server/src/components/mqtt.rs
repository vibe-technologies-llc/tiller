use std::time::Duration;

use tiller_config::{MqttQos, MqttTopic};
use tiller_protocol::{
    Call,
    calls::mqtt::{HearFromBroker, HeardFromBroker, PublishToBroker, PublishedToBroker},
};

use crate::{
    ApiError, App, Context, MqttError, Registry, RegistryError, Route,
    mqtt::{Mqtt, Sending, as_bytes, as_value},
};

const WILDCARDS: [char; 2] = ['+', '#'];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        PublishToBroker::METHOD,
        Some(Route::post("/server/mqtt/publish")),
        publish,
    )?;
    registry.add(
        HearFromBroker::METHOD,
        Some(Route::post("/server/mqtt/subscribe")),
        hear,
    )
}

fn configured(app: &App) -> Result<&Mqtt, ApiError> {
    let mqtt = app.mqtt();

    if mqtt.is_configured() {
        Ok(mqtt)
    } else {
        Err(ApiError::MethodNotFound)
    }
}

async fn publish(context: Context, asked: PublishToBroker) -> Result<PublishedToBroker, ApiError> {
    let app = &context.app;
    let mqtt = configured(app)?;
    let topic = topic_of(&asked.topic)?;

    mqtt.line()?
        .deliver(
            Sending {
                topic: topic.as_str(),
                payload: as_bytes(&asked.payload),
                qos: quality(mqtt, asked.qos)?,
                is_retained: asked.retain,
            },
            patience(asked.timeout, app.limits().mqtt.answer),
        )
        .await?;

    Ok(PublishedToBroker { topic: asked.topic })
}

async fn hear(context: Context, asked: HearFromBroker) -> Result<HeardFromBroker, ApiError> {
    let app = &context.app;
    let mqtt = configured(app)?;
    let topic = topic_of(&asked.topic)?;
    let qos = quality(mqtt, asked.qos)?;
    let within = patience(asked.timeout, app.limits().mqtt.longest_wait);

    let heard = tokio::select! {
        heard = mqtt.hear_once(topic.as_str(), qos, within) => heard?,
        () = app.restart().is_wanted() => return Err(MqttError::Ending.into()),
    };

    Ok(HeardFromBroker {
        topic: asked.topic,
        payload: as_value(&heard.payload),
    })
}

fn topic_of(topic: &str) -> Result<MqttTopic, ApiError> {
    if topic.contains(WILDCARDS) {
        return Err(ApiError::WildcardInTopic);
    }

    MqttTopic::try_from(topic.to_owned()).map_err(|_| ApiError::UnfitTopic(topic.to_owned()))
}

fn quality(mqtt: &Mqtt, asked: Option<u8>) -> Result<MqttQos, ApiError> {
    match asked {
        Some(qos) => MqttQos::try_from(qos).map_err(|_| ApiError::UnfitQuality(qos)),
        None => Ok(mqtt.default_qos()),
    }
}

fn patience(asked: Option<f64>, at_most: Duration) -> Duration {
    asked
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .map_or(at_most, |asked| asked.min(at_most))
}
