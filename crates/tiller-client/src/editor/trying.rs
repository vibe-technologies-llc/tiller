use std::time::Duration;

use tiller_gcode::check::{RenderedLine, Rendering};
use tiller_protocol::{
    ErrorCode,
    calls::checks::{MacroRendering, TriedMacro, TryMacroOut},
};

use super::manuscript::Revision;
use crate::{CallError, Session, Ticket};

pub(super) const ANSWERS_WITHIN: Duration = Duration::from_secs(4);

#[derive(Debug, Default)]
pub struct TryingOut {
    asked: Option<Asked>,
    tried: Option<(Revision, Rendering)>,
    waits: Option<Revision>,
}

#[derive(Debug)]
struct Asked {
    of: Option<Revision>,
    ticket: Ticket<TriedMacro>,
    until: Duration,
    is_given_up: bool,
}

impl TryingOut {
    pub fn forget(&mut self) {
        self.tried = None;

        if let Some(asked) = &mut self.asked {
            asked.of = None;
        }
    }

    pub fn keeps_waiting(&self, revision: Revision) -> bool {
        self.waits == Some(revision) && self.gives_up_at().is_some()
    }

    pub fn gives_up_at(&self) -> Option<Duration> {
        self.asked
            .as_ref()
            .filter(|asked| !asked.is_given_up)
            .map(|asked| asked.until)
    }

    pub fn take_the_answer(&mut self, session: &mut Session, current: Revision, now: Duration) {
        let Some(mut asked) = self.asked.take() else {
            return;
        };

        let is_of_this_text = asked.of == Some(current) && !asked.is_given_up;

        let Some(outcome) = asked.ticket.outcome() else {
            if now >= asked.until {
                if is_of_this_text {
                    self.tried = Some((current, Rendering::NotHere));
                }

                asked.is_given_up = true;
            }

            self.asked = Some(asked);
            return;
        };

        if let Err(CallError::Refused(refusal)) = outcome
            && refusal.code == ErrorCode::METHOD_NOT_FOUND
        {
            session.tries_no_macros_out();
        }

        if is_of_this_text {
            let rendering = outcome.as_ref().map_or(Rendering::NotHere, |tried| {
                rendering_of(tried.rendering.clone())
            });

            self.tried = Some((current, rendering));
        }
    }

    pub fn rendering(
        &mut self,
        session: &mut Session,
        current: Revision,
        now: Duration,
        question: impl FnOnce() -> TryMacroOut,
    ) -> Option<Rendering> {
        let rendering = self.rendering_if_there_is_one(session, current, now, question);

        self.waits = rendering.is_none().then_some(current);
        rendering
    }

    fn rendering_if_there_is_one(
        &mut self,
        session: &mut Session,
        current: Revision,
        now: Duration,
        question: impl FnOnce() -> TryMacroOut,
    ) -> Option<Rendering> {
        if !session.tries_macros_out() {
            return Some(Rendering::NotHere);
        }

        if let Some((of, rendering)) = &self.tried
            && *of == current
        {
            return Some(rendering.clone());
        }

        if let Some(asked) = &self.asked {
            return asked.is_given_up.then_some(Rendering::NotHere);
        }

        let Ok(ticket) = session.call(&question()) else {
            return Some(Rendering::NotHere);
        };

        self.asked = Some(Asked {
            of: Some(current),
            ticket,
            until: now + ANSWERS_WITHIN,
            is_given_up: false,
        });
        None
    }
}

fn rendering_of(rendering: MacroRendering) -> Rendering {
    match rendering {
        MacroRendering::NotHere => Rendering::NotHere,
        MacroRendering::NotUnderstood { line, reason } => Rendering::NotUnderstood { line, reason },
        MacroRendering::Refused { said } => Rendering::Refused { said },
        MacroRendering::Failed { reason } => Rendering::Failed { reason },

        MacroRendering::Done(lines) => Rendering::Done(
            lines
                .into_iter()
                .map(|line| RenderedLine {
                    text: line.text,
                    written_in_line: line.written_in_line,
                })
                .collect(),
        ),
    }
}
