use tiller_client::{Action, Blank, FileDeed, JobCard};

use super::{
    common::{ShownBlank, ShownFact},
    print::ShownParts,
    temperatures::ShownTemperatures,
};
use crate::{ShownButton, ShownTone, connection::View};

const PICTURE_PIXELS: u32 = 300;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownJobCard {
    pub job: Option<ShownJob>,
    pub blank: ShownBlank,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownJob {
    pub name: String,
    pub headline: String,
    pub tone: ShownTone,
    pub message: String,
    pub fraction: f64,
    pub share: String,
    pub left: Option<String>,
    pub facts: Vec<ShownFact>,
    pub temperatures: Vec<ShownFact>,
    pub picture: Option<String>,
    pub next: ShownButton,
    pub cancel: Option<ShownButton>,
    pub stop: ShownButton,
    pub afterwards: Option<ShownAfterwards>,
    pub parts: Option<ShownParts>,
    pub viewing: Option<String>,
    pub view_label: String,
    pub is_under_way: bool,
    pub is_old: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownAfterwards {
    pub words: String,
    pub call_off: ShownButton,
}

impl ShownJobCard {
    pub(crate) fn of(view: &View) -> Self {
        let blank = Blank::without_a_print(view.session);

        Self {
            job: JobCard::of(view.session, view.seconds_east())
                .map(|card| ShownJob::of(view, card)),
            blank: ShownBlank::new(blank.title, blank.words, false),
        }
    }
}

impl ShownJob {
    fn of(view: &View, card: JobCard) -> Self {
        Self {
            name: card.name,
            headline: card.headline.to_owned(),
            tone: card.tone.into(),
            message: card.message,
            fraction: card.progress,
            share: card.share,
            left: card.left,
            facts: card
                .facts
                .into_iter()
                .map(|fact| ShownFact::new(fact.label, fact.value))
                .collect(),
            temperatures: ShownTemperatures::facts(view),
            picture: view.printer().picture(PICTURE_PIXELS),
            next: view.deed(&card.deed),
            cancel: card.can_end.then(|| view.button(Action::Cancel)),
            stop: view.button(Action::EmergencyStop),
            afterwards: card.afterwards.map(|afterwards| ShownAfterwards {
                words: afterwards.words,
                call_off: view.deed(&afterwards.deed),
            }),
            parts: ShownParts::of(view),
            viewing: card.viewing.map(|path| path.to_string()),
            view_label: FileDeed::View.label().to_owned(),
            is_under_way: card.can_end,
            is_old: card.is_old,
        }
    }
}
