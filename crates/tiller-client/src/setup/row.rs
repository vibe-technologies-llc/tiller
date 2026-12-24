use tiller_protocol::calls::macros::{MacrosStanding, MacrosState, SectionStanding, SectionState};

use crate::{Session, Tone};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupRow {
    pub name: String,
    pub state: &'static str,
    pub tone: Tone,
    pub words: String,
}

impl SetupRow {
    pub const TITLE: &str = "What is there";

    pub fn all(session: &Session) -> Vec<Self> {
        session.setup().shown().map_or_default(|shown| {
            let macros = shown.macros.iter().map(Self::of_macros);
            let sections = shown.sections.iter().map(Self::of_a_section);

            macros.chain(sections).collect()
        })
    }

    pub fn in_words(&self) -> String {
        format!("{}: {}. {}", self.name, self.state, self.words)
    }

    fn of_macros(standing: &MacrosStanding) -> Self {
        let (state, tone) = match standing.state {
            MacrosState::Missing if standing.is_optional => ("Not installed", Tone::Quiet),
            MacrosState::Missing => ("Missing", Tone::Warning),
            MacrosState::NotIncluded if standing.is_optional => ("Not included", Tone::Quiet),
            MacrosState::NotIncluded => ("Not included", Tone::Warning),
            MacrosState::Current => ("There", Tone::Good),
            MacrosState::Older => ("Older", Tone::Warning),
            MacrosState::Edited => ("Edited", Tone::Quiet),
            MacrosState::AmongOthers => ("Among others", Tone::Quiet),
            MacrosState::Twice => ("Twice", Tone::Danger),
            MacrosState::OutOfSight => ("Cannot be seen", Tone::Quiet),
        };

        Self {
            name: standing.name.clone(),
            state,
            tone,
            words: standing.words.clone(),
        }
    }

    fn of_a_section(standing: &SectionStanding) -> Self {
        let (state, tone) = match standing.state {
            SectionState::There => ("There", Tone::Good),
            SectionState::Missing => ("Missing", Tone::Warning),
            SectionState::OutOfSight => ("Cannot be seen", Tone::Quiet),
        };

        Self {
            name: format!("[{}]", standing.name),
            state,
            tone,
            words: standing.words.clone(),
        }
    }
}
