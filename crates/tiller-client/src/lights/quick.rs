use super::{LightsDeed, SceneRow, StripCard, card::scenes_of};
use crate::{Action, Session, tell_apart::tell_apart};

#[derive(Clone, Debug, PartialEq)]
pub struct QuickLights {
    pub strips: Vec<QuickStrip>,
    pub scenes: Vec<SceneRow>,
}

impl QuickLights {
    pub const TITLE: &str = "Strips that follow prints";
    pub const PAGE: &str = "All lights";

    pub fn of(session: &Session) -> Option<Self> {
        let status = session
            .lights()
            .status()
            .filter(|status| !status.strips.is_empty())?;

        let mut strips = status
            .strips
            .iter()
            .map(|strip| StripCard::of(session, strip))
            .collect::<Vec<_>>();

        tell_apart(&mut strips);

        Some(Self {
            strips: strips.into_iter().map(QuickStrip::from).collect(),
            scenes: scenes_of(status),
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuickStrip {
    pub strip: String,
    pub name: String,
    pub is_used: bool,
    pub turn_refused: Option<String>,
    pub follow: Option<Action>,
}

impl QuickStrip {
    pub fn turned(&self, is_on: bool) -> Action {
        LightsDeed::Turn {
            strip: self.strip.clone(),
            is_on,
        }
        .into()
    }
}

impl From<StripCard> for QuickStrip {
    fn from(card: StripCard) -> Self {
        Self {
            strip: card.strip,
            name: card.name,
            is_used: card.is_used,
            turn_refused: card.turn_refused,
            follow: card.follow,
        }
    }
}
