use tiller_client::{DashboardCard, SpoolCard, SpoolChoice, SpoolPicker};

use crate::{PrinterArea, ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSpool {
    pub id: i64,
    pub title: String,
    pub about: String,
    pub colours: Vec<String>,
    pub colour_words: Option<String>,
    pub left: Option<String>,
    pub share: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSpoolCard {
    pub title: String,
    pub spool: Option<ShownSpool>,
    pub words: Option<String>,
    pub away: Option<String>,
    pub unreported: Option<String>,
    pub can_try_again: bool,
    pub try_again_label: String,
    pub change_label: String,
    pub change_spoken: String,
    pub change_refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSpoolChoices {
    pub title: String,
    pub search_label: String,
    pub search: String,
    pub rows: Vec<ShownSpoolChoice>,
    pub words: Option<String>,
    pub can_try_again: bool,
    pub try_again_label: String,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSpoolChoice {
    pub spool: Option<ShownSpool>,
    pub none_label: Option<String>,
    pub chosen_label: Option<String>,
    pub button: ShownButton,
}

impl ShownSpoolCard {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let session = view.session;

        view.wishes.times_asked_for(PrinterArea::Spools)?;

        if !session.spools().is_served() {
            return None;
        }

        let card = SpoolCard::of(session);

        Some(Self {
            title: DashboardCard::Spool.title().to_owned(),
            spool: card.spool.map(Into::into),
            words: card.words,
            away: card.away.map(str::to_owned),
            unreported: card.unreported,
            can_try_again: card.can_try_again,
            try_again_label: SpoolCard::TRY_AGAIN.to_owned(),
            change_label: SpoolCard::CHANGE.to_owned(),
            change_spoken: SpoolCard::CHANGE_SPOKEN.to_owned(),
            change_refused: card.change_refused,
        })
    }
}

impl ShownSpoolChoices {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let picker = view.wishes.spool_picker.as_ref()?;

        if !view.session.spools().is_served() {
            return None;
        }

        let choices = picker.choices(view.session);

        Some(Self {
            title: SpoolPicker::TITLE.to_owned(),
            search_label: SpoolPicker::SEARCH.to_owned(),
            search: picker.search().to_owned(),
            rows: choices
                .rows
                .into_iter()
                .map(|choice| ShownSpoolChoice::of(view, choice))
                .collect(),
            words: choices.words,
            can_try_again: choices.can_try_again,
            try_again_label: SpoolCard::TRY_AGAIN.to_owned(),
            refused: choices.refused,
        })
    }
}

impl ShownSpoolChoice {
    fn of(view: &View, choice: SpoolChoice) -> Self {
        Self {
            none_label: choice.spool.is_none().then(|| SpoolPicker::NONE.to_owned()),
            chosen_label: choice.is_active.then(|| SpoolPicker::CHOSEN.to_owned()),
            spool: choice.spool.map(Into::into),
            button: view.button(choice.action),
        }
    }
}

impl From<tiller_client::ShownSpool> for ShownSpool {
    fn from(spool: tiller_client::ShownSpool) -> Self {
        Self {
            about: spool.about(),
            colours: spool.colours.iter().map(ToString::to_string).collect(),
            id: spool.id,
            title: spool.title,
            colour_words: spool.colour_words,
            left: spool.left,
            share: spool.share,
        }
    }
}
