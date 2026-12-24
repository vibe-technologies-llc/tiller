use super::{ShownSpool, SpoolReason, store::Held};
use crate::{Phase, Session, action::server_listens, format};

const LEAST_TOLD: f64 = 0.05;

#[derive(Clone, Debug, PartialEq)]
pub struct SpoolCard {
    pub spool: Option<ShownSpool>,
    pub words: Option<String>,
    pub away: Option<&'static str>,
    pub unreported: Option<String>,
    pub can_try_again: bool,
    pub change_refused: Option<String>,
}

impl SpoolCard {
    pub const CHANGE: &str = "Change";
    pub const CHANGE_SPOKEN: &str = "Change the spool";
    pub const TRY_AGAIN: &str = "Try again";

    pub fn of(session: &Session) -> Self {
        let spools = session.spools();
        let is_away = spools.connected() == Some(false);
        let spool = match (spools.active(), spools.held()) {
            (Some(active), Held::Spool(spool)) if spool.id == active => Some(spool.shown()),
            _ => None,
        };

        let words = if spool.is_some() {
            None
        } else {
            Some(Self::words(session))
        };
        let unreported = spools
            .active()
            .map(|active| spools.pending_of(active))
            .filter(|length| *length >= LEAST_TOLD)
            .map(|length| format!("{} not reported yet", format::length(length)));

        Self {
            away: is_away.then_some(if spool.is_some() {
                "Spoolman is away. This is what was known last."
            } else {
                "Spoolman is away."
            }),
            unreported,
            can_try_again: spools.status_problem().is_some()
                || matches!(spools.held(), Held::Failed(_)),
            change_refused: Self::refusal(session),
            words,
            spool,
        }
    }

    fn words(session: &Session) -> String {
        let spools = session.spools();

        if let Some(problem) = spools.status_problem() {
            return format!("The spool could not be read: {problem}");
        }

        if !spools.is_known() {
            return match session.phase() {
                Phase::Offline | Phase::Refused => "The spool appears once the printer answers.",
                Phase::Opening | Phase::Waiting | Phase::Live => "Reading the spool",
            }
            .to_owned();
        }

        let Some(active) = spools.active() else {
            return "No spool is chosen, so nothing is counted.".to_owned();
        };

        match spools.held() {
            Held::Gone => format!("Spool #{active} is not in Spoolman."),
            Held::Failed(problem) => format!("Spool #{active} could not be read: {problem}"),
            Held::Unread | Held::Spool(_) => format!("Spool #{active} is chosen."),
        }
    }

    fn refusal(session: &Session) -> Option<String> {
        let spools = session.spools();

        server_listens(session.phase())
            .err()
            .or_else(|| (!spools.is_known()).then(|| SpoolReason::NotReadYet.into()))
            .or_else(|| SpoolReason::of_the_connection(spools.connected()).map(Into::into))
            .map(|reason| reason.to_string())
    }
}
