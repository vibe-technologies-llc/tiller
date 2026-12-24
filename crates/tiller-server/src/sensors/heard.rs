use std::{collections::VecDeque, mem};

use parking_lot::Mutex;
use tokio::sync::Notify;

use super::tracking::Measurement;

const MOST_WAITING: usize = 4096;

#[derive(Debug, Default)]
pub struct Heard {
    waiting: Mutex<VecDeque<Measurement>>,
    is_there_more: Notify,
}

impl Heard {
    pub fn add(&self, measurements: Vec<Measurement>) {
        if measurements.is_empty() {
            return;
        }

        let mut waiting = self.waiting.lock();

        waiting.extend(measurements);

        let too_many = waiting.len().saturating_sub(MOST_WAITING);

        waiting.drain(..too_many);
        drop(waiting);

        self.is_there_more.notify_one();
    }

    pub fn take(&self) -> VecDeque<Measurement> {
        mem::take(&mut self.waiting.lock())
    }

    pub async fn more(&self) {
        self.is_there_more.notified().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measurement(value: f64) -> Measurement {
        Measurement {
            provider: "sensor plug".to_owned(),
            parameter: "energy".to_owned(),
            value: Some(value),
        }
    }

    #[tokio::test]
    async fn what_was_heard_waits_in_its_order_and_the_oldest_is_forgotten() {
        let heard = Heard::default();

        heard.add(Vec::new());
        heard.add(vec![measurement(0.0), measurement(1.0)]);
        heard.add(
            (2_u16..4098)
                .map(|value| measurement(value.into()))
                .collect(),
        );
        heard.more().await;

        let taken = heard.take();

        assert_eq!(taken.len(), MOST_WAITING);
        assert_eq!(taken[0], measurement(2.0));
        assert_eq!(heard.take(), []);
    }
}
