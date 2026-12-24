use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, SystemTime},
};

use bytes::Bytes;
use serde_json::{Value, json};
use tiller_config::{MqttQos, MqttSection};
use tiller_protocol::{Call as _, calls::printer::EmergencyStop};
use tokio::{sync::Semaphore, time::timeout};

use super::{Line, Message, MqttError, Sending, topics::Topics};
use crate::{
    App, Context,
    access::BrokerRights,
    answered::{Answering, answering},
    detached::start_in_turn,
    rpc,
};

const SENT_AT: &str = "mqtt_timestamp";
const REMEMBERED: usize = 20;
const DUPLICATE: i64 = -10_000;
const TOO_LATE: i64 = 400;
const TOO_LARGE: i64 = 413;
const MILLISECONDS_BEGIN_AT: f64 = 1e11;
const MICROSECONDS_BEGIN_AT: f64 = 1e14;

pub struct Api {
    rights: BrokerRights,
    qos: MqttQos,
    request: String,
    response: Arc<str>,
    remembered: VecDeque<Value>,
    places: Arc<Semaphore>,
}

impl Api {
    pub fn new(app: &App, section: &MqttSection, topics: &Topics) -> Option<Self> {
        Some(Self {
            rights: BrokerRights::new(section.api.clone()?),
            qos: section.api_qos,
            request: topics.api_request(),
            response: topics.api_response().into(),
            remembered: VecDeque::new(),
            places: Arc::new(Semaphore::new(app.limits().mqtt.running_calls)),
        })
    }

    pub fn is_asked_at(&self, topic: &str) -> bool {
        self.request == topic
    }

    pub async fn take(&mut self, app: &App, line: &Line, message: &Message) {
        if message.is_retained || message.is_repeated {
            tracing::warn!("a call the MQTT broker had kept is not carried out");
            return;
        }

        let (request, refusals) = self.screen(&message.payload, line.since);
        let (answering, answered) = answering();

        let context = Context {
            app: app.clone(),
            visitor: Arc::new(app.access().visitor_over_a_broker(self.rights.clone())),
            connection: None,
            answered,
            places: Some(Arc::clone(&self.places)),
        };
        let way_back = WayBack {
            line: line.clone(),
            topic: Arc::clone(&self.response),
            qos: self.qos,
            within: app.limits().mqtt.answer,
        };

        start_in_turn(answer(context, request, refusals, way_back, answering)).await;
    }

    fn screen(&mut self, payload: &Bytes, since: SystemTime) -> (Option<Bytes>, Vec<Value>) {
        let Ok(mut parsed) = serde_json::from_slice::<Value>(payload) else {
            return (Some(payload.clone()), Vec::new());
        };

        let mut refusals = Vec::new();

        match &mut parsed {
            Value::Array(requests) => requests.retain_mut(|request| {
                let refusal = self.refuse(request, since);
                let is_let_through = refusal.is_none();

                refusals.extend(refusal);
                is_let_through
            }),

            request => refusals.extend(self.refuse(request, since)),
        }

        let is_nothing_left = match &parsed {
            Value::Array(requests) => requests.is_empty() && !refusals.is_empty(),
            _ => !refusals.is_empty(),
        };

        let left = (!is_nothing_left).then(|| Bytes::from(parsed.to_string()));

        (left, refusals)
    }

    fn refuse(&mut self, request: &mut Value, since: SystemTime) -> Option<Value> {
        let sent_at = request
            .get_mut("params")?
            .as_object_mut()?
            .remove(SENT_AT)
            .filter(|sent_at| !sent_at.is_null())?;

        if request["method"] == EmergencyStop::METHOD {
            return None;
        }

        if self.remembered.contains(&sent_at) {
            return Some(refusal(&request["id"], DUPLICATE, "Duplicate MQTT Request"));
        }

        if self.remembered.len() == REMEMBERED {
            self.remembered.pop_front();
        }

        let is_too_late = moment_of(&sent_at).is_some_and(|moment| moment < since);

        self.remembered.push_back(sent_at);

        is_too_late.then(|| {
            refusal(
                &request["id"],
                TOO_LATE,
                "It was sent before tillerd was connected to the broker, so it is not carried out",
            )
        })
    }
}

fn moment_of(sent_at: &Value) -> Option<SystemTime> {
    let number = sent_at.as_f64()?;

    let seconds = if number >= MICROSECONDS_BEGIN_AT {
        number / 1e6
    } else if number >= MILLISECONDS_BEGIN_AT {
        number / 1e3
    } else {
        number
    };

    SystemTime::UNIX_EPOCH.checked_add(Duration::try_from_secs_f64(seconds).ok()?)
}

fn refusal(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "error": {"code": code, "message": message}, "id": id})
}

struct WayBack {
    line: Line,
    topic: Arc<str>,
    qos: MqttQos,
    within: Duration,
}

impl WayBack {
    async fn send(&self, reply: String) -> Result<(), MqttError> {
        let sent = self.line.publish(Sending {
            topic: &self.topic,
            payload: Bytes::from(reply),
            qos: self.qos,
            is_retained: false,
        });

        timeout(self.within, sent)
            .await
            .map_err(|_| MqttError::PublishTookTooLong)?
    }
}

async fn answer(
    context: Context,
    request: Option<Bytes>,
    refusals: Vec<Value>,
    way_back: WayBack,
    _answering: Answering,
) {
    for refusal in refusals {
        let _is_sent = say(&way_back, refusal.to_string()).await;
    }

    let Some(request) = request else {
        return;
    };

    if let Some(reply) = rpc::answer(&context, &request).await
        && let Err(MqttError::TooLarge { largest }) = say(&way_back, reply).await
    {
        let id = serde_json::from_slice::<Value>(&request)
            .ok()
            .and_then(|request| request.get("id").cloned())
            .unwrap_or_default();
        let words = format!("The answer is larger than {largest} bytes, ask for less");

        let _is_sent = say(&way_back, refusal(&id, TOO_LARGE, &words).to_string()).await;
    }
}

async fn say(way_back: &WayBack, reply: String) -> Result<(), MqttError> {
    way_back
        .send(reply)
        .await
        .inspect_err(|error| tracing::debug!(%error, "an answer did not reach the MQTT broker"))
}

#[cfg(test)]
mod tests {
    use tiller_config::MqttApi;

    use super::*;

    const CONNECTED_AT: u64 = 1_700_000_000;

    fn api() -> Api {
        Api {
            rights: BrokerRights::new(MqttApi::default()),
            qos: MqttQos::default(),
            request: String::new(),
            response: "".into(),
            remembered: VecDeque::new(),
            places: Arc::new(Semaphore::new(1)),
        }
    }

    fn screened(api: &mut Api, request: &Value) -> (Option<Value>, Vec<i64>) {
        let since = SystemTime::UNIX_EPOCH + Duration::from_secs(CONNECTED_AT);
        let (left, refusals) = api.screen(&Bytes::from(request.to_string()), since);

        (
            left.map(|left| serde_json::from_slice(&left).unwrap()),
            refusals
                .iter()
                .map(|refusal| refusal["error"]["code"].as_i64().unwrap())
                .collect(),
        )
    }

    fn call(method: &str, sent_at: &Value) -> Value {
        json!({"jsonrpc": "2.0", "method": method, "id": 4, "params": {"mqtt_timestamp": sent_at}})
    }

    #[test]
    fn a_call_is_done_once_however_often_it_arrives() {
        let mut api = api();
        let request = call("printer.info", &json!(1_700_000_001_000_000_u64));

        let (first, _) = screened(&mut api, &request);
        let (second, refused) = screened(&mut api, &request);

        assert_eq!(first.unwrap()["params"], json!({}));
        assert_eq!((second, refused), (None, vec![DUPLICATE]));
    }

    #[test]
    fn a_call_sent_before_the_connection_stood_is_too_late_in_every_unit() {
        for sent_at in [
            json!(1_699_999_999),
            json!(1_699_999_999_000_u64),
            json!(1_699_999_999_000_000_u64),
        ] {
            let (left, refused) = screened(&mut api(), &call("printer.info", &sent_at));

            assert_eq!((left, refused), (None, vec![TOO_LATE]));
        }
    }

    #[test]
    fn a_stamp_that_is_no_time_only_tells_repeats_apart() {
        for sent_at in [json!("a7"), json!(1_700_000_003)] {
            let (left, refused) = screened(&mut api(), &call("printer.info", &sent_at));

            assert!(left.is_some() && refused.is_empty());
        }
    }

    #[test]
    fn a_wrong_clock_does_not_silence_the_emergency_stop() {
        let mut api = api();
        let stop = call("printer.emergency_stop", &json!(12));

        for _ in 0..2 {
            let (left, refused) = screened(&mut api, &stop);

            assert_eq!(left.unwrap()["method"], "printer.emergency_stop");
            assert_eq!(refused, [0_i64; 0]);
        }
    }

    #[test]
    fn only_what_is_refused_leaves_a_batch() {
        let batch = json!([
            call("printer.info", &json!(5)),
            {"jsonrpc": "2.0", "method": "server.info", "id": 5}
        ]);

        let (left, refused) = screened(&mut api(), &batch);

        assert_eq!(left.unwrap()[0]["method"], "server.info");
        assert_eq!(refused, [TOO_LATE]);
    }
}
