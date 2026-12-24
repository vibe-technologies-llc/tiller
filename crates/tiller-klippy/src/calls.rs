use std::collections::{HashMap, VecDeque};

use parking_lot::Mutex;
use serde::Serialize;
use serde_json::{Value, json};
use tiller_firmware::FirmwareError;
use tokio::sync::{Notify, oneshot};

const MOST_WAITING: usize = 4096;

pub type Reply = Result<Value, FirmwareError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    EmergencyStop,
    InTurn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Identify,
    ListEndpoints,
    ListObjects,
    Subscribe,
    Register,
}

#[derive(Debug)]
pub enum Asker {
    Caller(oneshot::Sender<Reply>),
    Link(Step),
}

#[derive(Debug, Default)]
struct Line {
    is_open: bool,
    last_id: u64,
    stops: VecDeque<Vec<u8>>,
    waiting: VecDeque<(u64, Vec<u8>)>,
    unanswered: HashMap<u64, Asker>,
}

impl Line {
    fn queue(&mut self, method: &str, params: &impl Serialize, asker: Asker, priority: Priority) {
        let id = self.last_id;
        let message = json!({"id": id, "method": method, "params": params});
        let message = message.to_string().into_bytes();

        match priority {
            Priority::EmergencyStop => self.stops.push_back(message),
            Priority::InTurn => self.waiting.push_back((id, message)),
        }

        self.unanswered.insert(id, asker);
    }
}

#[derive(Debug, Default)]
pub struct Calls {
    line: Mutex<Line>,
    has_messages: Notify,
}

impl Calls {
    pub fn open(&self) {
        self.line.lock().is_open = true;
    }

    pub fn close(&self) {
        let mut line = self.line.lock();

        *line = Line {
            last_id: line.last_id,
            ..Line::default()
        };
    }

    pub fn is_open(&self) -> bool {
        self.line.lock().is_open
    }

    pub fn call(
        &self,
        method: &str,
        params: &impl Serialize,
        priority: Priority,
    ) -> (u64, oneshot::Receiver<Reply>) {
        let (sender, receiver) = oneshot::channel();
        let mut line = self.line.lock();

        line.last_id += 1;

        let refusal = if !line.is_open {
            Some(FirmwareError::Disconnected)
        } else if priority == Priority::InTurn && line.waiting.len() >= MOST_WAITING {
            Some(FirmwareError::TooManyCalls {
                limit: MOST_WAITING,
            })
        } else {
            None
        };

        if let Some(refusal) = refusal {
            let _ = sender.send(Err(refusal));
        } else {
            line.queue(method, params, Asker::Caller(sender), priority);
            self.has_messages.notify_one();
        }

        (line.last_id, receiver)
    }

    pub fn ask(&self, step: Step, method: &str, params: &impl Serialize) {
        let mut line = self.line.lock();

        if line.is_open {
            line.last_id += 1;
            line.queue(method, params, Asker::Link(step), Priority::InTurn);
            self.has_messages.notify_one();
        }
    }

    pub fn give_up(&self, id: u64) {
        let mut line = self.line.lock();

        if line.unanswered.remove(&id).is_some() {
            line.waiting.retain(|(waiting, _)| *waiting != id);
        }
    }

    pub fn answered(&self, id: u64) -> Option<Asker> {
        self.line.lock().unanswered.remove(&id)
    }

    pub async fn next_message(&self) -> Vec<u8> {
        loop {
            if let Some(message) = self.take_message() {
                return message;
            }

            self.has_messages.notified().await;
        }
    }

    pub fn take_message(&self) -> Option<Vec<u8>> {
        let mut line = self.line.lock();

        line.stops
            .pop_front()
            .or_else(|| line.waiting.pop_front().map(|(_, message)| message))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Map;

    use super::*;

    fn methods(calls: &Calls) -> Vec<String> {
        std::iter::from_fn(|| calls.take_message())
            .map(|message| {
                let message: Value = serde_json::from_slice(&message).unwrap();

                message["method"].as_str().unwrap().to_owned()
            })
            .collect()
    }

    fn opened() -> Calls {
        let calls = Calls::default();

        calls.open();
        calls
    }

    #[test]
    fn a_stop_is_written_before_everything_that_waits_even_when_the_queue_is_full() {
        let calls = opened();
        let nothing = Map::<String, Value>::new();

        let mut waiting: Vec<_> = (0..MOST_WAITING)
            .map(|_| calls.call("gcode/script", &nothing, Priority::InTurn))
            .collect();
        let (_, mut refused) = calls.call("info", &nothing, Priority::InTurn);
        let (_, mut stop) = calls.call("emergency_stop", &nothing, Priority::EmergencyStop);

        assert!(matches!(
            refused.try_recv(),
            Ok(Err(FirmwareError::TooManyCalls { .. }))
        ));
        assert!(stop.try_recv().is_err());
        assert!(waiting.iter_mut().all(|(_, reply)| reply.is_empty()));

        let written = methods(&calls);

        assert_eq!(written.len(), MOST_WAITING + 1);
        assert_eq!(written[0], "emergency_stop");
    }

    #[test]
    fn a_stop_is_written_even_if_nobody_waits_for_its_answer() {
        let calls = opened();

        let (script, _) = calls.call(
            "gcode/script",
            &Map::<String, Value>::new(),
            Priority::InTurn,
        );
        let (stop, _) = calls.call(
            "emergency_stop",
            &Map::<String, Value>::new(),
            Priority::EmergencyStop,
        );

        calls.give_up(script);
        calls.give_up(stop);

        assert_eq!(methods(&calls), ["emergency_stop"]);
    }

    #[test]
    fn nothing_queued_outlives_the_connection() {
        let calls = opened();

        let (_, mut script) = calls.call(
            "gcode/script",
            &Map::<String, Value>::new(),
            Priority::InTurn,
        );
        let (_, mut stop) = calls.call(
            "emergency_stop",
            &Map::<String, Value>::new(),
            Priority::EmergencyStop,
        );

        calls.close();
        calls.open();

        assert_eq!(methods(&calls), Vec::<String>::new());
        assert_eq!(
            script.try_recv().unwrap_err(),
            oneshot::error::TryRecvError::Closed
        );
        assert_eq!(
            stop.try_recv().unwrap_err(),
            oneshot::error::TryRecvError::Closed
        );
    }
}
