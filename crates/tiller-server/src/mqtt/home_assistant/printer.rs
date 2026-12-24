use std::{collections::BTreeMap, time::Duration};

use jiff::Timestamp;
use serde_json::{Map, Value, json};
use tiller_firmware::Snapshot;
use tiller_protocol::{
    KlippyState,
    calls::{files::GcodeDetails, printer::ObjectSelection},
    objects::{
        DISPLAY_STATUS, DisplayStatus, HEATERS, JobState, PRINT_STATS, PrintStats,
        TemperatureSensor, VIRTUAL_SDCARD, VirtualSdcard,
    },
};
use tokio::time::Instant;

use super::Thermometer;
use crate::{
    App,
    gcodes::printed::{details_of, progress_of},
    print::Sight,
};

pub const STATES: [&str; 9] = [
    "standby",
    "printing",
    "paused",
    "complete",
    "cancelled",
    "error",
    "startup",
    "shutdown",
    "disconnected",
];

const LOOK_FOR_THE_METADATA_EVERY: Duration = Duration::from_secs(10);
const THE_END_WAVERS_BY: f64 = 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Printer {
    pub state: &'static str,
    file: Option<String>,
    progress: Option<f64>,
    ends_at: Option<f64>,
    temperatures: Map<String, Value>,
}

impl Printer {
    pub fn as_json(&self) -> Value {
        json!({
            "state": self.state,
            "file": self.file,
            "progress": self.progress,
            "ends_at": self.ends_at.and_then(as_written),
            "temperatures": self.temperatures,
        })
    }
}

fn as_written(unix: f64) -> Option<String> {
    let since = Duration::try_from_secs_f64(unix.round()).ok()?;

    Timestamp::from_second(since.as_secs().try_into().ok()?)
        .ok()
        .map(|moment| moment.to_string())
}

pub fn objects_shown(thermometers: &[Thermometer]) -> ObjectSelection {
    let fields =
        |names: &[&str]| Some(names.iter().copied().map(str::to_owned).collect::<Vec<_>>());

    let mut selection = BTreeMap::from([
        (HEATERS.to_owned(), fields(&["available_sensors"])),
        (
            PRINT_STATS.to_owned(),
            fields(&["filename", "state", "print_duration"]),
        ),
        (DISPLAY_STATUS.to_owned(), fields(&["progress"])),
        (
            VIRTUAL_SDCARD.to_owned(),
            fields(&["progress", "file_position"]),
        ),
    ]);

    selection.extend(
        thermometers
            .iter()
            .map(|thermometer| (thermometer.object.clone(), fields(&["temperature"]))),
    );

    selection
}

#[derive(Default)]
pub struct Facts {
    file: String,
    details: Option<GcodeDetails>,
    asked_at: Option<Instant>,
    ends_at: Option<f64>,
}

impl Facts {
    pub async fn learn(&mut self, app: &App) {
        let Sight::Printing(print) = app.print().sight() else {
            return;
        };

        if self.file != print.file {
            *self = Self {
                file: print.file,
                ..Self::default()
            };
        }

        let is_asked_lately = self
            .asked_at
            .is_some_and(|asked_at| asked_at.elapsed() < LOOK_FOR_THE_METADATA_EVERY);

        if self.details.is_none() && !is_asked_lately {
            self.asked_at = Some(Instant::now());
            self.details = details_of(app, &self.file).await;
        }
    }

    pub fn shown(
        &mut self,
        snapshot: &Snapshot,
        thermometers: &[Thermometer],
        now: f64,
    ) -> Printer {
        let status = &snapshot.status;
        let is_ready = snapshot.state == KlippyState::Ready;

        let print = status
            .read::<PrintStats>(PRINT_STATS)
            .filter(|_| is_ready)
            .unwrap_or_default();
        let card = status
            .read::<VirtualSdcard>(VIRTUAL_SDCARD)
            .unwrap_or_default();
        let details = self
            .details
            .as_ref()
            .filter(|_| self.file == print.filename);

        let is_a_print = !print.filename.is_empty() && print.state != JobState::Standby;
        let progress = match print.state {
            JobState::Complete => 1.0,
            _ => progress_of(&card, details),
        };
        let left = print.state.is_active().then(|| {
            let shown = status
                .read::<DisplayStatus>(DISPLAY_STATUS)
                .map(|display| display.progress);

            time_left(print.print_duration, shown, progress, details)
        });

        self.ends_at = settled(self.ends_at, left.flatten().map(|left| now + left));

        Printer {
            state: word_for(snapshot.state, print.state),
            file: is_a_print.then_some(print.filename),
            progress: is_a_print.then(|| (progress * 100.0).round()),
            ends_at: self.ends_at,
            temperatures: thermometers
                .iter()
                .map(|thermometer| {
                    let temperature = status
                        .read::<TemperatureSensor>(&thermometer.object)
                        .filter(|_| is_ready)
                        .and_then(|sensor| sensor.temperature)
                        .map(|temperature| (temperature * 10.0).round() / 10.0);

                    (thermometer.key.clone(), json!(temperature))
                })
                .collect(),
        }
    }
}

pub fn word_in(snapshot: &Snapshot) -> &'static str {
    let print = snapshot
        .status
        .read::<PrintStats>(PRINT_STATS)
        .unwrap_or_default();

    word_for(snapshot.state, print.state)
}

fn word_for(klippy: KlippyState, print: JobState) -> &'static str {
    match (klippy, print) {
        (KlippyState::Startup, _) => "startup",
        (KlippyState::Shutdown, _) => "shutdown",
        (KlippyState::Disconnected, _) => "disconnected",
        (KlippyState::Error, _) | (KlippyState::Ready, JobState::Error) => "error",
        (KlippyState::Ready, JobState::Standby) => "standby",
        (KlippyState::Ready, JobState::Printing) => "printing",
        (KlippyState::Ready, JobState::Paused) => "paused",
        (KlippyState::Ready, JobState::Complete) => "complete",
        (KlippyState::Ready, JobState::Cancelled) => "cancelled",
    }
}

fn time_left(
    elapsed: f64,
    shown: Option<f64>,
    progress: f64,
    details: Option<&GcodeDetails>,
) -> Option<f64> {
    let is_ahead = |left: &f64| left.is_finite() && *left > 0.0;
    let at = |progress: f64| Some(elapsed / progress - elapsed).filter(is_ahead);

    details
        .and_then(|details| details.estimated_time)
        .map(|estimate| estimate - elapsed)
        .filter(is_ahead)
        .or_else(|| at(shown?))
        .or_else(|| at(progress))
}

fn settled(before: Option<f64>, now: Option<f64>) -> Option<f64> {
    match (before, now) {
        (Some(before), Some(now)) if (before - now).abs() < THE_END_WAVERS_BY => Some(before),
        _ => now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(state: KlippyState, status: Value) -> Snapshot {
        Snapshot {
            state,
            status: serde_json::from_value(status).unwrap(),
            ..Snapshot::default()
        }
    }

    fn extruder() -> Vec<Thermometer> {
        vec![Thermometer {
            object: "extruder".to_owned(),
            key: "extruder".to_owned(),
        }]
    }

    fn printing(progress: f64, elapsed: f64) -> Snapshot {
        snapshot(
            KlippyState::Ready,
            json!({
                "print_stats":
                    {"filename": "benchy.gcode", "state": "printing", "print_duration": elapsed},
                "virtual_sdcard": {"progress": progress},
                "extruder": {"temperature": 214.96}
            }),
        )
    }

    #[test]
    fn a_print_is_told_with_its_end_by_the_clock() {
        let shown = Facts::default().shown(&printing(0.25, 100.0), &extruder(), 1_000.0);

        assert_eq!(
            shown.as_json(),
            json!({
                "state": "printing",
                "file": "benchy.gcode",
                "progress": 25.0,
                "ends_at": "1970-01-01T00:21:40Z",
                "temperatures": {"extruder": 215.0}
            })
        );
    }

    #[test]
    fn the_end_holds_still_while_it_wavers_by_less_than_a_minute() {
        let mut facts = Facts::default();

        let first = facts.shown(&printing(0.25, 100.0), &[], 1_000.0);
        let second = facts.shown(&printing(0.25, 110.0), &[], 1_010.0);
        let later = facts.shown(&printing(0.25, 200.0), &[], 1_100.0);

        assert_eq!(first.ends_at, second.ends_at);
        assert_ne!(second.ends_at, later.ends_at);
    }

    #[test]
    fn without_klipper_nothing_measured_is_told() {
        let away = snapshot(
            KlippyState::Disconnected,
            json!({
                "print_stats": {"filename": "benchy.gcode", "state": "printing"},
                "extruder": {"temperature": 214.9}
            }),
        );

        let shown = Facts::default()
            .shown(&away, &extruder(), 1_000.0)
            .as_json();

        assert_eq!(shown["state"], "disconnected");
        assert_eq!(shown["file"], Value::Null);
        assert_eq!(shown["temperatures"], json!({"extruder": null}));
    }
}
