use tiller_protocol::calls::cameras::{CameraName, CameraSource};

use super::{CameraChange, CameraReason, Finish};
use crate::{Action, Effect, Offer, Question, Reason, Session, action::server_listens};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraDeed {
    PutOn {
        source: CameraSource,
        name: Option<CameraName>,
    },
    Switch {
        uid: String,
        is_on: bool,
    },
    Change(CameraChange),
    Keep,
    TakeBack,
    Remove {
        uid: String,
        name: String,
    },
}

impl CameraDeed {
    pub fn label(&self) -> &'static str {
        match self {
            Self::PutOn { .. } => "Put on",
            Self::Switch { is_on: true, .. } => "Switch on",
            Self::Switch { is_on: false, .. } => "Switch off",
            Self::Change(change) => change.label(),
            Self::Keep => "Keep",
            Self::TakeBack => "Take back",
            Self::Remove { .. } => "Remove",
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refused(session), self.question()) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refused(session) {
            return Err(reason);
        }

        let (title, words) = match self.question() {
            Some(question) => (question.title, question.consequence),
            None => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    pub(crate) fn finish(&self) -> Option<Finish> {
        match self {
            Self::Keep => Some(Finish::Keep),
            Self::TakeBack => Some(Finish::TakeBack),
            _ => None,
        }
    }

    fn refused(&self, session: &Session) -> Option<Reason> {
        if let Err(reason) = server_listens(session.phase()) {
            return Some(reason);
        }

        let cameras = session.cameras();

        if !cameras.is_known() {
            return Some(CameraReason::NotReadYet.into());
        }

        if !cameras.serves_its_own() {
            return Some(CameraReason::NoneOfItsOwn.into());
        }

        let reason = match self {
            Self::PutOn { source, .. } => {
                let is_on = cameras
                    .ours()
                    .iter()
                    .any(|camera| camera.settings.source.is_the_same_camera_as(source));

                if cameras.missing_program().is_some() {
                    Some(CameraReason::NoProgram)
                } else {
                    is_on.then_some(CameraReason::OnAlready)
                }
            }

            Self::Switch { uid, .. } | Self::Remove { uid, .. } => match cameras.ours_called(uid) {
                None => Some(CameraReason::NotThere),

                Some(camera) if matches!(self, Self::Switch { .. }) => cameras
                    .has_changes(camera)
                    .then_some(CameraReason::ChangesOpen),

                Some(_) => None,
            },

            Self::Change(_) => cameras.set_up().is_none().then_some(CameraReason::NotOpen),

            Self::Keep | Self::TakeBack => {
                match cameras.set_up().and_then(|uid| cameras.ours_called(uid)) {
                    None => Some(CameraReason::NotOpen),
                    Some(camera) if cameras.has_changes(camera) => None,
                    Some(_) => Some(CameraReason::NothingChanged),
                }
            }
        };

        reason.map(Into::into)
    }

    fn question(&self) -> Option<Question> {
        let Self::Remove { name, .. } = self else {
            return None;
        };

        Some(Question {
            title: format!("Remove {name}?"),
            consequence:
                "No app shows it anymore, and its settings are gone. The camera itself can \
                          be put on again."
                    .to_owned(),
            yes: "Remove".to_owned(),
            no: "Keep".to_owned(),
            is_provisional: false,
        })
    }
}

impl From<CameraDeed> for Action {
    fn from(deed: CameraDeed) -> Self {
        Self::Camera(deed)
    }
}
