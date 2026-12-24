use crate::{Session, Tone, setup::in_a_row};

const TOO_LITTLE_VOLTAGE: u32 = 1;
const SLOWED_DOWN: u32 = 1 << 1 | 1 << 2;
const TOO_HOT: u32 = 1 << 3;
const BEFORE_NOW: u32 = 16;

const A_BETTER_SUPPLY: &str = "Use the power supply made for this board and a short, thick cable. A \
                               print may fail while the voltage drops.";
const MORE_AIR: &str = "Give it a heat sink or a fan, or keep it away from the heat of the printer. \
                        It slows itself down until it is cooler.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineNote {
    pub tone: Tone,
    pub title: String,
    pub words: String,
}

impl MachineNote {
    pub const TITLE: &str = "Warnings";
    pub(super) const OF_THE_SERVER: &str = "The server warns";

    pub fn all(session: &Session) -> Vec<Self> {
        let throttling = of_the_throttling(session.computer().throttled().bits);

        throttling
            .into_iter()
            .chain(of_the_server(session))
            .collect()
    }

    pub fn mark(session: &Session) -> Option<String> {
        let count = Self::all(session)
            .iter()
            .filter(|note| note.tone != Tone::Quiet)
            .count();

        match count {
            0 => None,
            1 => Some("1 warning".to_owned()),
            count => Some(format!("{count} warnings")),
        }
    }
}

fn of_the_server(session: &Session) -> Vec<MachineNote> {
    let Some(server) = session.server() else {
        return Vec::new();
    };

    let failed = (!server.failed_components.is_empty()).then(|| MachineNote {
        tone: Tone::Warning,
        title: format!(
            "The server could not start {}",
            in_a_row(&server.failed_components)
        ),
        words: "What belongs to it is missing in every app. The server's log says why.".to_owned(),
    });

    failed
        .into_iter()
        .chain(server.warnings.iter().map(|warning| MachineNote {
            tone: Tone::Warning,
            title: MachineNote::OF_THE_SERVER.to_owned(),
            words: warning.trim().to_owned(),
        }))
        .collect()
}

pub(super) fn of_the_throttling(bits: u32) -> Vec<MachineNote> {
    let is_now = |which: u32| bits & which != 0;
    let was_before = |which: u32| !is_now(which) && bits >> BEFORE_NOW & which != 0;

    let note = |tone, title: &str, words: &str| MachineNote {
        tone,
        title: title.to_owned(),
        words: words.to_owned(),
    };

    let mut notes = Vec::new();

    if is_now(TOO_LITTLE_VOLTAGE) {
        notes.push(note(
            Tone::Danger,
            "The computer gets too little voltage",
            A_BETTER_SUPPLY,
        ));
    } else if was_before(TOO_LITTLE_VOLTAGE) {
        notes.push(note(
            Tone::Quiet,
            "The computer had too little voltage since it was switched on",
            A_BETTER_SUPPLY,
        ));
    }

    if is_now(TOO_HOT) {
        notes.push(note(Tone::Warning, "The computer is too hot", MORE_AIR));
    } else if was_before(TOO_HOT) {
        notes.push(note(
            Tone::Quiet,
            "The computer was too hot since it was switched on",
            MORE_AIR,
        ));
    }

    if notes.is_empty() && is_now(SLOWED_DOWN) {
        notes.push(note(
            Tone::Warning,
            "The computer has slowed itself down",
            "Its board does so when it is too hot or gets too little voltage.",
        ));
    } else if notes.is_empty() && was_before(SLOWED_DOWN) {
        notes.push(note(
            Tone::Quiet,
            "The computer slowed itself down since it was switched on",
            "Its board does so when it is too hot or gets too little voltage.",
        ));
    }

    notes
}
