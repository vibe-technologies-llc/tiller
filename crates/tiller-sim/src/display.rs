use std::time::Duration;

use serde_json::{Value, json};

const PROGRESS_LASTS: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default)]
pub struct Display {
    message: Option<String>,
    progress: Option<f64>,
    progress_ends: Duration,
}

impl Display {
    pub fn show(&mut self, message: &str) {
        self.message = (!message.is_empty()).then(|| message.to_owned());
    }

    pub fn set_progress(&mut self, percent: f64, now: Duration) {
        self.progress = Some((percent / 100.0).clamp(0.0, 1.0));
        self.progress_ends = now + PROGRESS_LASTS;
    }

    pub fn forget_old_progress(&mut self, is_printing: bool, now: Duration) {
        if !is_printing && now > self.progress_ends {
            self.progress = None;
        }
    }

    pub fn status(&self, file_progress: f64) -> Value {
        json!({
            "progress": self.progress.unwrap_or(file_progress),
            "message": self.message
        })
    }
}
