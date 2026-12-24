use std::time::Duration;

use tiller_protocol::calls::printer::Acknowledged;

use super::Session;
use crate::{CallError, Ticket};

const PAUSES: [&str; 4] = ["PAUSE", "M600", "M25", "M0"];
const STOPS: [&str; 3] = ["M112", "FIRMWARE_RESTART", "RESTART"];

#[derive(Clone, Debug)]
pub struct OwnDeed {
    at: Duration,
    ticket: Ticket<Acknowledged>,
}

#[derive(Clone, Debug, Default)]
pub struct OwnDeeds {
    pub pause: Option<OwnDeed>,
    pub stop: Option<OwnDeed>,
}

impl OwnDeed {
    pub fn explains(&self, happened: Duration, within: Duration) -> bool {
        let was_refused = matches!(self.ticket.outcome(), Some(Err(CallError::Refused(_))));

        !was_refused && happened <= self.at + within && self.at <= happened + within
    }
}

impl OwnDeeds {
    pub fn add(&mut self, later: &Self) {
        if later.pause.is_some() {
            self.pause.clone_from(&later.pause);
        }

        if later.stop.is_some() {
            self.stop.clone_from(&later.stop);
        }
    }
}

impl Session {
    pub(crate) fn own_deeds(&self) -> &OwnDeeds {
        &self.own_deeds
    }

    pub(super) fn note_our_pause(&mut self, at: Duration, ticket: &Ticket<Acknowledged>) {
        self.own_deeds.pause = Some(OwnDeed {
            at,
            ticket: ticket.clone(),
        });
    }

    pub(super) fn note_our_stop(&mut self, at: Duration, ticket: &Ticket<Acknowledged>) {
        self.own_deeds.stop = Some(OwnDeed {
            at,
            ticket: ticket.clone(),
        });
    }

    pub(super) fn note_what_a_script_does(
        &mut self,
        at: Duration,
        script: &str,
        ticket: &Ticket<Acknowledged>,
    ) {
        let holds = |commands: &[&str]| {
            script
                .lines()
                .filter_map(|line| line.split_whitespace().next())
                .any(|word| {
                    commands
                        .iter()
                        .any(|command| command.eq_ignore_ascii_case(word))
                })
        };

        if holds(&PAUSES) {
            self.note_our_pause(at, ticket);
        }

        if holds(&STOPS) {
            self.note_our_stop(at, ticket);
        }
    }
}
