use std::time::Duration;

use tiller_protocol::objects;

use crate::{
    Action, Day, Phase, Question, Session, ShownJob, ShownTemperature, Thermal, Tone,
    calendar::time_of_day, format,
};

#[derive(Clone, Debug, PartialEq)]
pub struct OverviewRow {
    pub state: &'static str,
    pub tone: Tone,
    pub job: Option<ShownJob>,
    pub temperatures: Vec<(String, String)>,
    pub words: String,
    pub stop_refused: Option<String>,
}

impl OverviewRow {
    pub const TITLE: &str = "All printers";
    pub const SIGN_IN: &str = "Open this printer to sign in.";

    pub fn of(
        session: &Session,
        watching_since: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let summary = session.summary();
        let is_live = session.phase() == Phase::Live
            && !summary.is_trouble
            && session.known().old_since.is_none();
        let words = if session.phase() == Phase::Offline {
            let since = session.known().old_since.unwrap_or(watching_since);
            let day = Day::of(since, &seconds_east).day_and_month();
            let time = time_of_day(since, session.units().clock, seconds_east);

            format!("No connection since {day} at {time}.")
        } else if session.wants_a_key() {
            Self::SIGN_IN.to_owned()
        } else if summary.words.is_empty() {
            summary.advice.to_owned()
        } else {
            summary.words
        };
        let temperatures = if is_live {
            Thermal::all(session)
                .into_iter()
                .map(|thermal| {
                    let shown = ShownTemperature::of(session, &thermal.object);
                    let value = if shown.is_on {
                        let target = session.units().degrees.target(Some(shown.target));

                        format!("{} / {target}", shown.temperature)
                    } else {
                        shown.temperature
                    };

                    (thermal.name, value)
                })
                .collect()
        } else {
            Vec::new()
        };

        Self {
            state: summary.headline,
            tone: summary.tone,
            job: is_live.then(|| ShownJob::of(session)).flatten(),
            temperatures,
            words,
            stop_refused: session
                .offer(&Action::EmergencyStop)
                .reason()
                .map(ToString::to_string),
        }
    }

    pub fn in_short(&self) -> String {
        match &self.job {
            Some(job) => {
                format!("{} · {}", self.state, format::whole_progress(job.progress))
            }

            None => self.state.to_owned(),
        }
    }

    pub fn stop(name: &str) -> String {
        format!("Stop {name}")
    }

    pub fn stop_question(name: Option<&str>) -> Question {
        Question {
            title: format!("{}?", Self::stop(name.unwrap_or("the printer"))),
            consequence: format!(
                "Klipper shuts down at once: heaters and motors go off, and a print is lost. {} \
                 stops without this question.",
                crate::STOP_KEY.shown
            ),
            yes: "Stop".to_owned(),
            no: "Back".to_owned(),
            is_provisional: false,
        }
    }

    pub fn open(name: &str) -> String {
        format!("Open {name}")
    }

    pub fn header_stop(name: &str) -> String {
        format!(
            "The stop at the top and {} stop {name} only.",
            crate::STOP_KEY.shown
        )
    }

    pub fn left(job: &ShownJob) -> String {
        format!("{} left", job.left.as_deref().unwrap_or(format::UNKNOWN))
    }
}

pub(crate) fn fields(object: &str) -> Option<Vec<String>> {
    let names: &[&str] = match object {
        objects::WEBHOOKS => &["state", "state_message"],
        objects::PRINT_STATS => &[
            "state",
            "message",
            "filename",
            "print_duration",
            "total_duration",
        ],
        objects::VIRTUAL_SDCARD | objects::DISPLAY_STATUS => &["progress"],
        objects::PAUSE_RESUME => &["is_paused"],

        name if crate::Heater::is_one(name) || name.starts_with("temperature_fan ") => {
            &["temperature", "target"]
        }

        name if name.starts_with("temperature_sensor ")
            || name.starts_with("temperature_probe ") =>
        {
            &["temperature"]
        }

        name if crate::FilamentSensor::is_one(name) => &["enabled", "filament_detected"],

        _ => return None,
    };

    Some(names.iter().map(|name| (*name).to_owned()).collect())
}
