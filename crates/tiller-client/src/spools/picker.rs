use super::{ShownSpool, SpoolCard, SpoolDeed, spool::plain};
use crate::{Action, Session, format};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpoolPicker {
    search: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpoolChoices {
    pub rows: Vec<SpoolChoice>,
    pub words: Option<String>,
    pub can_try_again: bool,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpoolChoice {
    pub spool: Option<ShownSpool>,
    pub is_active: bool,
    pub action: Action,
}

impl SpoolPicker {
    pub const TITLE: &str = "Choose a spool";
    pub const SEARCH: &str = "Search the spools";
    pub const NONE: &str = "No spool";
    pub const CHOSEN: &str = "Chosen";
    pub const MOST: usize = 100;

    pub fn search_for(&mut self, text: String) {
        self.search = text;
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn choices(&self, session: &Session) -> SpoolChoices {
        let spools = session.spools();
        let active = spools.active();
        let wanted: Vec<_> = plain(&self.search)
            .split_whitespace()
            .map(str::to_owned)
            .collect();

        let mut found: Vec<_> = spools
            .list()
            .unwrap_or_default()
            .iter()
            .filter(|spool| spool.has(&wanted))
            .collect();

        found.sort_by_key(|spool| (Some(spool.id) != active, spool.id));

        let none = SpoolChoice {
            spool: None,
            is_active: spools.is_known() && active.is_none(),
            action: SpoolDeed::TakeAway.into(),
        };
        let rows = found.iter().take(Self::MOST).map(|spool| {
            let shown = spool.shown();

            SpoolChoice {
                is_active: Some(shown.id) == active,
                action: SpoolDeed::Choose {
                    id: shown.id,
                    name: shown.title.clone(),
                }
                .into(),
                spool: Some(shown),
            }
        });

        let problem = spools.list_problem();
        let words = if let Some(problem) = problem {
            Some(format!("The spools could not be read: {problem}"))
        } else {
            match spools.list() {
                None => Some("Reading the spools".to_owned()),
                Some([]) => Some("Spoolman has no spool.".to_owned()),

                Some(_) if found.is_empty() => {
                    Some(format!("No spool is about “{}”", self.search.trim()))
                }

                Some(_) if found.len() > Self::MOST => Some(format!(
                    "The first {} of {}. Search to narrow them down.",
                    Self::MOST,
                    format::counted(found.len(), "spool")
                )),

                Some(_) => None,
            }
        };

        SpoolChoices {
            rows: std::iter::once(none).chain(rows).collect(),
            words,
            can_try_again: problem.is_some(),
            refused: SpoolCard::of(session).change_refused,
        }
    }
}
