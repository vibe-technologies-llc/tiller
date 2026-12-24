use std::collections::BTreeSet;

use tiller_protocol::calls::machine::{InstanceIds, ServiceState, SystemInfo};

use super::MachineDeed;
use crate::{Phase, Session, Tone, natural};

const USUAL_KLIPPER: &str = "klipper";
const KLIPPERS_OWN_BOARD: &str = "klipper_mcu";
const RUNS_AND_ENDS: &str = "exited";
const TRIED_AGAIN: &str = "auto-restart";

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceRow {
    pub name: String,
    pub about: &'static str,
    pub headline: &'static str,
    pub tone: Tone,
    pub deeds: Vec<MachineDeed>,
}

impl ServiceRow {
    pub const TITLE: &str = "Services";
    pub const NONE: &str = "The server manages no services of this computer.";

    pub fn all(session: &Session) -> Option<Vec<Self>> {
        let system = session.computer().system().told()?;
        let is_old = matches!(session.phase(), Phase::Offline | Phase::Refused);

        let mut names: Vec<_> = system
            .available_services
            .iter()
            .chain(system.service_state.keys())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        names.sort_by(|one, other| natural::by_name(one, other));

        Some(
            names
                .into_iter()
                .map(|name| Self::of(system, name, is_old))
                .collect(),
        )
    }

    fn of(system: &SystemInfo, name: &str, is_old: bool) -> Self {
        let state = system.service_state.get(name).cloned().unwrap_or_default();
        let is_the_server = is_the_server(system, name);
        let (headline, tone) = in_words(&state);
        let named = |deed: fn(String) -> MachineDeed| deed(name.to_owned());

        let restart = named(|name| MachineDeed::RestartService { name });
        let stop = named(|name| MachineDeed::StopService { name });
        let start = named(|name| MachineDeed::StartService { name });

        Self {
            name: name.to_owned(),
            about: if is_the_server {
                "What this app speaks to"
            } else if runs_klipper(&system.instance_ids, name) {
                "Runs the printer"
            } else {
                ""
            },
            headline,
            tone: if is_old { Tone::Quiet } else { tone },
            deeds: if is_the_server {
                vec![restart]
            } else if may_be_stopped(&state) {
                vec![restart, stop]
            } else {
                vec![start]
            },
        }
    }
}

pub(super) fn is_the_server(system: &SystemInfo, name: &str) -> bool {
    !name.is_empty() && system.instance_ids.moonraker == name
}

pub(super) fn runs_klipper(instances: &InstanceIds, name: &str) -> bool {
    let is_another_klipper = name.strip_prefix(USUAL_KLIPPER).is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(['-', '_', '@']) || rest.starts_with(is_a_digit)
    });

    name == KLIPPERS_OWN_BOARD
        || !name.is_empty() && instances.klipper == name
        || is_another_klipper
}

fn is_a_digit(letter: char) -> bool {
    letter.is_ascii_digit()
}

fn may_be_stopped(state: &ServiceState) -> bool {
    !matches!(
        state.active_state.as_str(),
        "inactive" | "failed" | "deactivating"
    )
}

fn in_words(state: &ServiceState) -> (&'static str, Tone) {
    match state.active_state.as_str() {
        "active" if state.sub_state == RUNS_AND_ENDS => ("Done", Tone::Quiet),
        "active" => ("Running", Tone::Good),
        "reloading" => ("Reading its settings again", Tone::Warning),

        "activating" if state.sub_state == TRIED_AGAIN => {
            ("Fails, and is started again", Tone::Danger)
        }

        "activating" => ("Starting", Tone::Warning),
        "deactivating" => ("Stopping", Tone::Warning),
        "inactive" => ("Stopped", Tone::Quiet),
        "failed" => ("Failed", Tone::Danger),
        _ => ("Not known", Tone::Quiet),
    }
}
