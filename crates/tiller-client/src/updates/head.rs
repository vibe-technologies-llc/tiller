use super::{
    UpdateDeed,
    deed::{is_beside_tillerd, programs},
};
use crate::{Deed, Session, Tone, format};

#[derive(Clone, Debug, PartialEq)]
pub struct UpdatesHead {
    pub headline: String,
    pub tone: Tone,
    pub words: &'static str,
    pub deeds: Vec<Deed>,
}

impl UpdatesHead {
    pub const TITLE: &str = "Updates";
    pub const DETAILS: &str = "Details";

    pub fn shared_refusal(session: &Session) -> Option<String> {
        session
            .offer(&UpdateDeed::Look.into())
            .reason()
            .map(ToString::to_string)
    }

    pub fn of(session: &Session) -> Option<Self> {
        session.updates().status().told()?;

        let programs = programs(session);
        let news = programs.iter().filter(|program| program.has_news()).count();

        let (headline, tone) = match news {
            0 => ("Nothing newer is known".to_owned(), Tone::Quiet),
            news => (
                format!("Something newer of {}", format::counted(news, "program")),
                Tone::Good,
            ),
        };
        let words = if is_beside_tillerd(session) {
            "As of the last look. The server fetches nothing by itself."
        } else {
            "As of the last look."
        };

        Some(Self {
            headline,
            tone,
            words,
            deeds: [UpdateDeed::Everything, UpdateDeed::Look]
                .into_iter()
                .map(as_a_deed)
                .collect(),
        })
    }
}

pub(super) fn as_a_deed(deed: UpdateDeed) -> Deed {
    Deed {
        label: deed.short_label().to_owned(),
        action: deed.into(),
    }
}
