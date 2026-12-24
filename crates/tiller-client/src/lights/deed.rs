use tiller_protocol::{
    calls::lights::{LightsStatus, StripFollows, StripNow},
    lights::Look,
};

use super::{
    DraftToKeep, LightsReason, ShownLights,
    words::{fit_to_read, look_in_words, name_of_a_strip, strip_called},
};
use crate::{Action, Effect, Offer, Question, Reason, Session, action::server_listens};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LightsDeed {
    Turn {
        strip: String,
        is_on: bool,
    },
    Show {
        strip: String,
        part: Option<String>,
        look: Look,
    },
    FollowThePrint {
        strip: String,
        part: Option<String>,
    },
    Apply {
        scene: String,
    },
    DeleteScene {
        scene: String,
    },
    Forget {
        strip: String,
    },
    Preview,
    EndPreview,
    Keep,
}

pub(crate) enum LightsWork {
    Deed(LightsDeed),
    Keep(DraftToKeep),
}

impl LightsDeed {
    pub const FOLLOW: &str = "Follow the print again";

    pub fn label(&self) -> String {
        match self {
            Self::Turn { is_on: true, .. } => "Turn on".to_owned(),
            Self::Turn { is_on: false, .. } => "Turn off".to_owned(),
            Self::Show { .. } => "Show this colour".to_owned(),
            Self::FollowThePrint { .. } => Self::FOLLOW.to_owned(),
            Self::Apply { scene } => fit_to_read(scene),
            Self::DeleteScene { .. } => ShownLights::DELETE.to_owned(),
            Self::Forget { .. } => "Forget this strip".to_owned(),
            Self::Preview => "Preview on the lights".to_owned(),
            Self::EndPreview => "End the preview".to_owned(),
            Self::Keep => "Keep".to_owned(),
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refused(session), self.question(session)) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refused(session) {
            return Err(reason);
        }

        let (title, words) = match (self.question(session), self) {
            (Some(question), _) => (question.title, question.consequence),

            (None, Self::Turn { strip, is_on }) => (
                format!(
                    "Turn {} {}?",
                    name_of(session, strip),
                    if *is_on { "on" } else { "off" }
                ),
                if *is_on {
                    "It follows prints from then on.".to_owned()
                } else {
                    "It goes dark and is left alone from then on.".to_owned()
                },
            ),

            (None, Self::Show { strip, part, look }) => (
                format!(
                    "Light {} of {}?",
                    part.as_deref().unwrap_or("all"),
                    name_of(session, strip)
                ),
                format!(
                    "It shows {} until it is given back or the next print begins.",
                    look_in_words(*look)
                ),
            ),

            (None, Self::Apply { scene }) => (
                format!("Show the scene {}?", fit_to_read(scene)),
                "It stays until the lights are given back or the next print begins.".to_owned(),
            ),

            (None, _) => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    fn refused(&self, session: &Session) -> Option<Reason> {
        let lights = session.lights();
        let status = match status_to_work_on(session) {
            Ok(status) => status,
            Err(reason) => return Some(reason),
        };

        match self {
            Self::Turn { strip, .. } | Self::Forget { strip } => strip_called(status, strip)
                .is_none()
                .then_some(LightsReason::Gone),

            Self::Show { strip, .. } => match used(status, strip) {
                Err(reason) => Some(reason),
                Ok(strip) => (!strip.is_there).then_some(LightsReason::Gone),
            },

            Self::FollowThePrint { strip, part } => match used(status, strip) {
                Err(reason) => Some(reason),

                Ok(strip) => {
                    let is_held = match part {
                        Some(_) => strip.held.iter().any(|held| held.part == *part),
                        None => is_away_from_the_print(strip),
                    };

                    (!is_held).then_some(LightsReason::FollowsAlready)
                }
            },

            Self::Apply { scene } | Self::DeleteScene { scene } => {
                (!status.scenes.iter().any(|known| known.name == *scene))
                    .then_some(LightsReason::SceneGone)
            }

            Self::Preview => lights.refuses_a_preview(),

            Self::EndPreview => (!lights.trial().is_wanted()).then_some(LightsReason::NoPreview),

            Self::Keep => lights.refuses_to_keep(),
        }
        .map(Into::into)
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let (title, consequence, yes, no) = match self {
            Self::DeleteScene { scene } => (
                format!("Delete the scene {}?", fit_to_read(scene)),
                "The lights stay as they are.",
                "Delete",
                "Keep it",
            ),

            Self::Forget { strip } => (
                format!("Forget {}?", name_of(session, strip)),
                "Its parts and what they show are gone for good. A strip that comes back is offered \
                 again as a new one.",
                "Forget it",
                "Keep it",
            ),

            _ => return None,
        };

        Some(Question {
            title,
            consequence: consequence.to_owned(),
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }
}

impl LightsWork {
    pub fn offer(&self, session: &Session) -> Offer {
        let draft = match self {
            Self::Deed(deed) => return deed.offer(session),
            Self::Keep(draft) => draft,
        };

        match status_to_work_on(session) {
            Err(reason) => Offer::Refused(reason),

            Ok(status) => draft
                .refused(status)
                .map_or(Offer::Ready, |reason| Offer::Refused(reason.into())),
        }
    }
}

fn status_to_work_on(session: &Session) -> Result<&LightsStatus, Reason> {
    server_listens(session.phase())?;

    let lights = session.lights();

    if lights.is_served() == Some(false) {
        return Err(LightsReason::NotServed.into());
    }

    lights
        .status()
        .ok_or_else(|| LightsReason::NotReadYet.into())
}

fn name_of(session: &Session, strip: &str) -> String {
    session.lights().status().map_or_else(
        || fit_to_read(strip),
        |status| name_of_a_strip(status, strip),
    )
}

pub(super) fn is_away_from_the_print(strip: &StripNow) -> bool {
    !strip.held.is_empty() || strip.follows == StripFollows::Outside
}

fn used<'a>(status: &'a LightsStatus, strip: &str) -> Result<&'a StripNow, LightsReason> {
    let strip = strip_called(status, strip).ok_or(LightsReason::Gone)?;

    if strip.settings.is_used {
        Ok(strip)
    } else {
        Err(LightsReason::NotUsed)
    }
}

impl From<LightsDeed> for Action {
    fn from(deed: LightsDeed) -> Self {
        Self::Lights(deed)
    }
}
