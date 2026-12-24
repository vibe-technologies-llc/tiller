use std::time::Duration;

use crate::{Day, Session, format, natural};

const TRIGGERED: &str = "triggered";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endstops {
    pub rows: Vec<EndstopRow>,
    pub asked: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndstopRow {
    pub name: String,
    pub state: &'static str,
    pub is_triggered: bool,
}

impl Endstops {
    pub const TITLE: &str = "Endstops";
    pub const INVITATION: &str =
        "Klipper looks at each of them once. The motors have to stand still for it.";
    pub const NONE: &str = "Klipper knows of no endstop.";

    pub fn of(session: &Session, seconds_east: impl Fn(Duration) -> i32) -> Option<Self> {
        let asked = session.computer().endstops()?;
        let today = Day::of(session.now(), &seconds_east);

        let mut rows: Vec<_> = asked
            .states
            .iter()
            .map(|(name, state)| {
                let is_triggered = state.eq_ignore_ascii_case(TRIGGERED);

                EndstopRow {
                    name: name.clone(),
                    state: if is_triggered { "Triggered" } else { "Open" },
                    is_triggered,
                }
            })
            .collect();

        rows.sort_by(|one, other| natural::by_name(&one.name, &other.name));

        Some(Self {
            rows,
            asked: format!(
                "As they were at {}",
                format::time_in_a_log(asked.at, today, session.units().clock, seconds_east)
            ),
        })
    }
}
