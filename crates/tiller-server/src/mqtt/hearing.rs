use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use bytes::Bytes;
use parking_lot::Mutex;
use tiller_config::MqttQos;
use tokio::sync::Notify;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Message {
    pub payload: Bytes,
    pub is_retained: bool,
    pub is_repeated: bool,
    pub line: u64,
}

type Hears = Arc<dyn Fn(&Message) + Send + Sync>;

struct Ear {
    id: u64,
    qos: MqttQos,
    hears: Hears,
}

#[derive(Default)]
pub struct Ears {
    all: Mutex<BTreeMap<String, Vec<Ear>>>,
    last_id: AtomicU64,
    changed: Notify,
}

#[must_use = "nothing is heard once this is dropped"]
pub(crate) struct Hearing {
    ears: Arc<Ears>,
    topic: String,
    id: u64,
}

impl Ears {
    pub fn hear(
        self: &Arc<Self>,
        topic: &str,
        qos: MqttQos,
        hears: impl Fn(&Message) + Send + Sync + 'static,
    ) -> Hearing {
        let id = self.last_id.fetch_add(1, Ordering::Relaxed);

        self.all
            .lock()
            .entry(topic.to_owned())
            .or_default()
            .push(Ear {
                id,
                qos,
                hears: Arc::new(hears),
            });
        self.changed.notify_one();

        Hearing {
            ears: Arc::clone(self),
            topic: topic.to_owned(),
            id,
        }
    }

    pub fn wanted(&self) -> BTreeMap<String, MqttQos> {
        self.all
            .lock()
            .iter()
            .filter_map(|(topic, ears)| {
                Some((topic.clone(), ears.iter().map(|ear| ear.qos).max()?))
            })
            .collect()
    }

    pub async fn change(&self) {
        self.changed.notified().await;
    }

    pub fn tell(&self, topic: &str, message: &Message) {
        let everybody = self
            .all
            .lock()
            .get(topic)
            .into_iter()
            .flatten()
            .map(|ear| Arc::clone(&ear.hears))
            .collect::<Vec<_>>();

        for hears in everybody {
            hears(message);
        }
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        let mut all = self.ears.all.lock();

        if let Some(ears) = all.get_mut(&self.topic) {
            ears.retain(|ear| ear.id != self.id);

            if ears.is_empty() {
                all.remove(&self.topic);
            }
        }

        self.ears.changed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(payload: &'static str) -> Message {
        Message {
            payload: Bytes::from(payload),
            is_retained: false,
            is_repeated: false,
            line: 1,
        }
    }

    #[test]
    fn everybody_hears_the_topic_they_asked_for_until_they_leave() {
        let ears = Arc::<Ears>::default();
        let heard = Arc::<Mutex<Vec<(u8, Bytes)>>>::default();

        let ear = |name: u8, topic, qos| {
            let heard = Arc::clone(&heard);

            ears.hear(topic, qos, move |message| {
                heard.lock().push((name, message.payload.clone()));
            })
        };

        let first = ear(1, "plug", MqttQos::AtMostOnce);
        let second = ear(2, "plug", MqttQos::ExactlyOnce);
        let _third = ear(3, "meter", MqttQos::AtMostOnce);

        assert_eq!(ears.wanted()["plug"], MqttQos::ExactlyOnce);

        ears.tell("plug", &message("on"));
        drop(second);
        ears.tell("plug", &message("off"));

        assert_eq!(
            *heard.lock(),
            [(1, "on".into()), (2, "on".into()), (1, "off".into())]
        );
        assert_eq!(ears.wanted()["plug"], MqttQos::AtMostOnce);

        drop(first);

        assert!(!ears.wanted().contains_key("plug"));
    }
}
