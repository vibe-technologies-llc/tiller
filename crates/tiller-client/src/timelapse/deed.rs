use tiller_protocol::calls::timelapse::TimelapseMode;

use super::{SettingChange, TimelapseReason, film::Film};
use crate::{
    Action, Effect, FilePath, FileWork, Offer, Question, Reason, Session, action::server_listens,
};

const PARKING_BEGINS: &str = "Park the nozzle during this print?";
const WHAT_PARKING_DOES: &str = "From the next layer on the nozzle goes aside for every picture and waits \
                                 there. That takes time at each layer and can leave marks on the part.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelapseDeed {
    Set(SettingChange),
    Render,
    SavePictures,
    Delete { film: FilePath },
}

impl TimelapseDeed {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Set(change) => change.label(),
            Self::Render => "Make the video",
            Self::SavePictures => "Save the pictures",
            Self::Delete { .. } => "Delete",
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

        let (title, words) = match self.question(session) {
            Some(question) => (question.title, question.consequence),
            None => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    pub(crate) fn files(&self, session: &Session) -> Option<FileWork> {
        let Self::Delete { film } = self else {
            return None;
        };

        let picture = Film::picture_beside(session.files(), film);

        Some(FileWork::Delete {
            items: [Some(film.clone()), picture]
                .into_iter()
                .flatten()
                .collect(),
            holding: None,
        })
    }

    fn refused(&self, session: &Session) -> Option<Reason> {
        if let Err(reason) = server_listens(session.phase()) {
            return Some(reason);
        }

        if let Some(files) = self.files(session) {
            return files.offer(session).reason().cloned();
        }

        let timelapse = session.timelapse();

        if timelapse.is_absent() {
            return Some(TimelapseReason::NoTimelapse.into());
        }

        if !timelapse.is_known() {
            return Some(TimelapseReason::NotReadYet.into());
        }

        match self {
            Self::Set(change) => change.refused(timelapse.settings()).map(Into::into),
            Self::Render => no_video_now(session),
            Self::SavePictures => no_packing_now(session),
            Self::Delete { .. } => None,
        }
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let (title, consequence, yes, no) = match self {
            Self::Set(change) if parks_from_now_on(change, session) => (
                PARKING_BEGINS.to_owned(),
                WHAT_PARKING_DOES,
                "Park it",
                "Leave it",
            ),

            Self::Delete { film } => (
                format!("Delete {}?", film.name()),
                "It is gone for good, and there is no way to make it again.",
                "Delete",
                "Keep",
            ),

            Self::Set(_) | Self::Render | Self::SavePictures => return None,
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

impl From<TimelapseDeed> for Action {
    fn from(deed: TimelapseDeed) -> Self {
        Self::Timelapse(deed)
    }
}

impl From<TimelapseReason> for Reason {
    fn from(reason: TimelapseReason) -> Self {
        Self::Timelapse(reason)
    }
}

fn parks_from_now_on(change: &SettingChange, session: &Session) -> bool {
    let parks = |settings: &tiller_protocol::calls::timelapse::TimelapseSettings| {
        settings.enabled && settings.parkhead && settings.mode == TimelapseMode::LayerMacro
    };

    let before = session.timelapse().settings();
    let after = change.over(before);

    session.printer().has_a_job() && !parks(before) && parks(&after)
}

fn no_video_now(session: &Session) -> Option<Reason> {
    let timelapse = session.timelapse();
    let recorded = timelapse.recorded();
    let is_printing = session.printer().has_a_job();

    if timelapse.render().is_some() {
        return Some(TimelapseReason::BeingMade.into());
    }

    if is_printing && !timelapse.is_ours() {
        return Some(Reason::Printing);
    }

    if recorded.pictures == 0 {
        return Some(TimelapseReason::NoPictures.into());
    }

    let comes_by_itself = timelapse.settings().autorender || recorded.waits_for_its_video;

    (is_printing && comes_by_itself).then(|| TimelapseReason::MadeAfterThePrint.into())
}

fn no_packing_now(session: &Session) -> Option<Reason> {
    let timelapse = session.timelapse();

    if session.printer().has_a_job() {
        Some(Reason::Printing)
    } else if timelapse.recorded().pictures == 0 {
        Some(TimelapseReason::NoPictures.into())
    } else {
        None
    }
}
