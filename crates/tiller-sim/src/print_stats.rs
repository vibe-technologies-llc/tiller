use std::time::Duration;

use serde_json::{Value, json};
use tiller_protocol::objects::JobState;

const NO_FILAMENT: f64 = 0.000_000_1;

#[derive(Clone, Debug, Default)]
pub struct PrintStats {
    filename: String,
    message: String,
    state: JobState,
    started: Option<Duration>,
    paused: Option<Duration>,
    paused_before: Duration,
    total: Duration,
    before_extrusion: Duration,
    filament_used: f64,
    total_layer: Option<u32>,
    current_layer: Option<u32>,
}

impl PrintStats {
    pub fn load(&mut self, filename: &str) {
        *self = Self {
            filename: filename.to_owned(),
            ..Self::default()
        };
    }

    pub fn start(&mut self, now: Duration) {
        if self.started.is_none() {
            self.started = Some(now);
        } else if let Some(paused) = self.paused.take() {
            self.paused_before += now.saturating_sub(paused);
        }

        self.state = JobState::Printing;
        self.message.clear();
    }

    pub fn pause(&mut self, now: Duration) {
        self.paused.get_or_insert(now);

        if self.state != JobState::Error {
            self.state = JobState::Paused;
        }
    }

    pub fn finish(&mut self, state: JobState, message: &str, now: Duration) {
        let Some(started) = self.started.take() else {
            return;
        };

        self.state = state;
        message.clone_into(&mut self.message);
        self.total = now.saturating_sub(started);
    }

    pub fn note_extrusion(&mut self, length: f64, now: Duration) {
        let (Some(started), None) = (self.started, self.paused) else {
            return;
        };
        let had_extruded = self.has_extruded();

        self.filament_used += length;

        if !had_extruded {
            self.before_extrusion = now.saturating_sub(started + self.paused_before);
        }
    }

    pub fn set_layers(&mut self, total: Option<u32>, current: Option<u32>) {
        let current = current.or(self.current_layer);

        if total == Some(0) {
            self.total_layer = None;
            self.current_layer = None;
        } else if total.is_some() && total != self.total_layer {
            self.total_layer = total;
            self.current_layer = Some(0);
        }

        if let (Some(total), Some(current)) = (self.total_layer, current) {
            self.current_layer = Some(current.min(total));
        }
    }

    pub fn status(&self, now: Duration) -> Value {
        let total = self
            .started
            .map_or(self.total, |started| now.saturating_sub(started));
        let paused_now = self
            .started
            .and(self.paused)
            .map_or(Duration::ZERO, |paused| now.saturating_sub(paused));

        let printing = if self.has_extruded() {
            total.saturating_sub(self.before_extrusion + self.paused_before + paused_now)
        } else {
            Duration::ZERO
        };

        json!({
            "filename": self.filename,
            "total_duration": total.as_secs_f64(),
            "print_duration": printing.as_secs_f64(),
            "filament_used": self.filament_used,
            "state": self.state,
            "message": self.message,
            "info": {
                "total_layer": self.total_layer,
                "current_layer": self.current_layer
            }
        })
    }

    fn has_extruded(&self) -> bool {
        self.filament_used >= NO_FILAMENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn heating_and_pauses_are_not_time_spent_printing() {
        let mut stats = PrintStats::default();

        stats.load("benchy.gcode");
        stats.start(at(10));
        stats.note_extrusion(5.0, at(70));
        stats.pause(at(100));
        stats.start(at(130));

        let printed = stats.status(at(140));

        assert_eq!(printed["total_duration"], 130.0);
        assert_eq!(printed["print_duration"], 40.0);
    }

    #[test]
    fn layers_count_from_the_total_on_and_never_past_it() {
        let mut stats = PrintStats::default();

        stats.set_layers(None, Some(3));

        assert!(stats.status(at(0))["info"]["current_layer"].is_null());

        stats.set_layers(Some(20), None);

        assert_eq!(stats.status(at(0))["info"]["current_layer"], 0);

        stats.set_layers(None, Some(25));

        assert_eq!(
            stats.status(at(0))["info"],
            json!({"total_layer": 20, "current_layer": 20})
        );
    }
}
