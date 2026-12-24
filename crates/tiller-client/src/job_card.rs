use std::time::Duration;

use tiller_protocol::{
    calls::power::{PowerChange, WaitingPower},
    objects::JobState,
};

use crate::{
    Action, FilePath, Job, Layer, Phase, Printer, Session, Tone, format, format::UNKNOWN,
    machine::off_after_this_print, printer::words_for,
};

const WITHOUT_A_NAME: &str = "A print without a name";

#[derive(Clone, Debug, PartialEq)]
pub struct JobCard {
    pub name: String,
    pub headline: &'static str,
    pub tone: Tone,
    pub message: String,
    pub progress: f64,
    pub share: String,
    pub left: Option<String>,
    pub facts: Vec<Fact>,
    pub deed: Deed,
    pub viewing: Option<FilePath>,
    pub afterwards: Option<Afterwards>,
    pub can_end: bool,
    pub is_old: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deed {
    pub action: Action,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Afterwards {
    pub words: String,
    pub deed: Deed,
}

impl JobCard {
    pub fn of(session: &Session, seconds_east: impl Fn(Duration) -> i32) -> Option<Self> {
        let known = session.known();
        let printer = known.printer;
        let job = printer.job();
        let state = printer.job_state();
        let has_a_job = printer.has_a_job();

        if state == JobState::Standby && !has_a_job {
            return None;
        }

        let is_old = known.old_since.is_some();
        let is_followed = !session.summary().is_trouble;
        let left = job.time_left.best();
        let ends_at = left
            .filter(|_| is_followed && state == JobState::Printing)
            .map(|left| {
                let now = session.now();

                format::clock(now + left, now, session.units().clock, seconds_east)
            });

        Some(Self {
            name: match job.name() {
                "" => WITHOUT_A_NAME.to_owned(),
                name => name.to_owned(),
            },
            headline: words_for(state),
            tone: if is_followed {
                tone(state)
            } else {
                Tone::Quiet
            },
            message: message(job, has_a_job),
            progress: job.progress,
            share: format::progress(job.progress),
            left: left
                .filter(|_| has_a_job && is_followed)
                .map(format::duration),
            facts: if has_a_job {
                facts_of_a_running_print(printer, ends_at)
            } else {
                facts_of_an_ended_print(job)
            },
            deed: deed(printer),
            viewing: viewing(session, &job.file),
            afterwards: (!is_old)
                .then_some(printer.waiting_power())
                .and_then(afterwards),
            can_end: has_a_job,
            is_old,
        })
    }
}

fn tone(state: JobState) -> Tone {
    match state {
        JobState::Standby | JobState::Cancelled => Tone::Quiet,
        JobState::Printing | JobState::Complete => Tone::Good,
        JobState::Paused => Tone::Warning,
        JobState::Error => Tone::Danger,
    }
}

fn deed(printer: &Printer) -> Deed {
    if printer.has_a_job() {
        let [pause_or_resume, _] = printer.job_actions();

        return Deed {
            label: pause_or_resume.label(),
            action: pause_or_resume,
        };
    }

    Deed {
        action: Action::Start {
            file: printer.job().file.clone(),
        },
        label: "Print again".to_owned(),
    }
}

fn viewing(session: &Session, file: &str) -> Option<FilePath> {
    let is_reached = session.phase() == Phase::Live;

    FilePath::of_a_gcode(file).filter(|path| is_reached && path.has_toolpaths())
}

fn afterwards(power: &WaitingPower) -> Option<Afterwards> {
    let computer = power.waiting.as_ref().map(|waiting| {
        match waiting.change {
            PowerChange::Shutdown => "The computer switches off after this print",
            PowerChange::Reboot => "The computer restarts after this print",
        }
        .to_owned()
    });
    let names: Vec<_> = power
        .devices
        .iter()
        .map(|waiting| waiting.device.clone())
        .collect();
    let devices = (!names.is_empty()).then(|| off_after_this_print(&names));

    let words: Vec<_> = devices.into_iter().chain(computer).collect();

    (!words.is_empty()).then(|| Afterwards {
        words: words.join(". "),
        deed: Deed {
            label: Action::CallOffPower.label(),
            action: Action::CallOffPower,
        },
    })
}

fn message(job: &Job, has_a_job: bool) -> String {
    let said = match job.message.trim() {
        "" if has_a_job => job.display_message.trim(),
        message => message,
    };

    said.to_owned()
}

fn facts_of_a_running_print(printer: &Printer, ends_at: Option<String>) -> Vec<Fact> {
    let job = printer.job();

    vec![
        fact("Done at", ends_at.unwrap_or_else(|| UNKNOWN.to_owned())),
        fact("Layer", job.layer.map_or_else(|| UNKNOWN.to_owned(), layer)),
        fact("Printing for", format::duration(job.elapsed)),
        fact("Filament", filament(job)),
        fact("Speed", format::percentage(printer.speed_factor())),
        fact("Flow", format::percentage(printer.flow())),
    ]
}

fn facts_of_an_ended_print(job: &Job) -> Vec<Fact> {
    vec![
        fact("Printed for", format::duration(job.elapsed)),
        fact("With pauses", format::duration(job.elapsed_with_pauses)),
        fact("Filament", filament(job)),
    ]
}

fn fact(label: &'static str, value: String) -> Fact {
    Fact { label, value }
}

fn layer(layer: Layer) -> String {
    match layer.total {
        Some(total) => format!("{} of {total}", layer.current),
        None => layer.current.to_string(),
    }
}

fn filament(job: &Job) -> String {
    let used = format::length(job.filament_used);

    match job.filament_needed {
        Some(needed) => format!("{used} of {}", format::length(needed)),
        None => used,
    }
}
