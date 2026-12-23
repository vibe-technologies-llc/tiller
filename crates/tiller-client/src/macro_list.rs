use crate::{Macro, Session};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroList {
    search: String,
    is_unfolded: bool,
}

impl MacroList {
    pub const FEW: usize = 8;
    pub const SEARCH: &str = "Search the macros";

    pub fn all(session: &Session) -> Vec<Macro> {
        session
            .known()
            .printer
            .macros()
            .iter()
            .filter(|known| !known.is_hidden)
            .cloned()
            .collect()
    }

    pub fn are_many(all: &[Macro]) -> bool {
        all.len() > Self::FEW
    }

    pub fn search_for(&mut self, text: String) {
        self.search = text;
    }

    pub fn turn_over(&mut self) {
        self.is_unfolded = !self.is_unfolded;
    }

    pub fn is_unfolded(&self) -> bool {
        self.is_unfolded
    }

    pub fn shown(&self, all: &[Macro]) -> Vec<Macro> {
        let words = self.words();
        let most = if self.is_unfolded || !words.is_empty() {
            all.len()
        } else {
            Self::FEW
        };

        all.iter()
            .filter(|known| words.iter().all(|word| is_about(known, word)))
            .take(most)
            .cloned()
            .collect()
    }

    pub fn fold(&self, all: &[Macro]) -> Option<String> {
        if !Self::are_many(all) || !self.words().is_empty() {
            return None;
        }

        Some(if self.is_unfolded {
            "Show fewer".to_owned()
        } else {
            format!("Show all {}", all.len())
        })
    }

    pub fn found_nothing(&self, all: &[Macro]) -> Option<String> {
        self.shown(all)
            .is_empty()
            .then(|| format!("No macro is about “{}”", self.search.trim()))
    }

    fn words(&self) -> Vec<String> {
        plain(&self.search)
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }
}

fn is_about(known: &Macro, word: &str) -> bool {
    let description = known.description.as_deref().unwrap_or_default();

    plain(&known.name).contains(word) || plain(description).contains(word)
}

fn plain(text: &str) -> String {
    text.to_lowercase().replace('_', " ")
}
