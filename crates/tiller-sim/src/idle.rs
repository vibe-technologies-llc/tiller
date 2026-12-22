use std::time::Duration;

use serde_json::{Value, json};

pub const IDLE_TIMEOUT: Duration = Duration::from_mins(10);

const READY_AFTER: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Printing,
    Ready,
}

#[derive(Clone, Debug, Default)]
pub struct Idle {
    state: State,
    printing_since: Duration,
    last_busy: Duration,
}

impl Idle {
    pub fn note_motion(&mut self, now: Duration) {
        self.last_busy = now;

        if self.state != State::Printing {
            self.state = State::Printing;
            self.printing_since = now;
        }
    }

    pub fn is_printing(&self) -> bool {
        self.state == State::Printing
    }

    pub fn has_timed_out(&mut self, is_busy: bool, now: Duration) -> bool {
        if is_busy {
            self.last_busy = now;
            return false;
        }

        let quiet = now.saturating_sub(self.last_busy);

        match self.state {
            State::Idle => false,

            State::Printing => {
                if quiet >= READY_AFTER {
                    self.state = State::Ready;
                }

                false
            }

            State::Ready => {
                let is_over = quiet >= IDLE_TIMEOUT;

                if is_over {
                    self.state = State::Idle;
                }

                is_over
            }
        }
    }

    pub fn status(&self, now: Duration) -> Value {
        let printing = if self.is_printing() {
            now.saturating_sub(self.printing_since)
        } else {
            Duration::ZERO
        };

        json!({
            "state": match self.state {
                State::Idle => "Idle",
                State::Printing => "Printing",
                State::Ready => "Ready",
            },
            "printing_time": printing.as_secs_f64(),
            "idle_timeout": IDLE_TIMEOUT.as_secs_f64()
        })
    }
}
