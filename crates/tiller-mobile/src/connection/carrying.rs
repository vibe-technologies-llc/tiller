use std::time::{Duration, Instant};

use tiller_client::{ArchiveWords, Phase, Reason, Session, Ticket, format, with_token};
use tiller_protocol::{
    Secret,
    calls::{
        access::GetOneShotToken,
        files::{PackFiles, PackedFiles},
    },
};

use super::core::Core;

const LONGEST_WAIT_FOR_A_TOKEN: Duration = Duration::from_secs(5);
const LONGEST_WAIT_TO_PACK: Duration = Duration::from_secs(5);

impl Core {
    pub fn with_a_fresh_token(&self, address: &str) -> Option<String> {
        let mut asked: Option<Ticket<Secret>> = None;
        let until = Instant::now() + LONGEST_WAIT_FOR_A_TOKEN;

        let answered = self.stir.wait_for(until, || {
            if let Some(ticket) = &asked {
                return ticket.outcome().map(|answer| {
                    let token = answer.as_ref().ok()?;

                    Some(with_token(address, token))
                });
            }

            let run = self.open_run()?;

            match run.link.read(Session::phase) {
                Phase::Waiting | Phase::Live => asked = run.link.call(&GetOneShotToken {}).ok(),
                Phase::Refused => return Some(None),
                Phase::Offline | Phase::Opening => {}
            }

            None
        });

        answered.flatten()
    }

    pub fn pack(&self, call: &PackFiles) -> Result<PackedFiles, String> {
        let mut asked: Option<Ticket<PackedFiles>> = None;
        let until = Instant::now() + LONGEST_WAIT_TO_PACK;

        let answered = self.stir.wait_for(until, || {
            if let Some(ticket) = &asked {
                return ticket.outcome().map(|answer| match answer {
                    Ok(packed) => Ok(packed.clone()),
                    Err(problem) => Err(ArchiveWords::problem(problem)),
                });
            }

            let run = self.open_run()?;

            match run.link.read(Session::phase) {
                Phase::Waiting | Phase::Live => match run.link.call(call) {
                    Ok(ticket) => asked = Some(ticket),
                    Err(problem) => return Some(Err(format::sentence(&problem.to_string()))),
                },

                Phase::Refused => return Some(Err(Reason::RefusedByServer.to_string())),
                Phase::Offline | Phase::Opening => {}
            }

            None
        });

        answered.unwrap_or_else(|| Err(Reason::NotConnected.to_string()))
    }
}
