use tiller_client::{
    Films, SettingKnob, ShownSetting, TimelapseBlank, TimelapseChoices, TimelapseHead, ToSetUp,
};

use super::common::{ShownBlank, ShownFact, counted};
use crate::{ShownButton, ShownScale, ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTimelapse {
    pub blank: Option<ShownBlank>,
    pub head: Option<ShownTimelapseHead>,
    pub to_set_up: Option<ShownToSetUp>,
    pub switch: Option<ShownTimelapseSetting>,
    pub settings: Vec<ShownTimelapseSetting>,
    pub films: Vec<ShownFilm>,
    pub more_films: u32,
    pub films_blank: Option<ShownBlank>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTimelapseHead {
    pub headline: String,
    pub tone: ShownTone,
    pub words: String,
    pub trouble: Option<String>,
    pub rendering: Option<ShownRendering>,
    pub facts: Vec<ShownFact>,
    pub picture: Option<String>,
    pub caption: String,
    pub buttons: Vec<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownRendering {
    pub words: String,
    pub fraction: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownToSetUp {
    pub title: String,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTimelapseSetting {
    pub setting: String,
    pub label: String,
    pub help: Option<String>,
    pub knob: ShownSettingKnob,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ShownSettingKnob {
    Switch {
        is_on: bool,
    },
    Number {
        value: f64,
        scale: ShownScale,
    },
    Choice {
        options: Vec<String>,
        chosen: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFilm {
    pub path: String,
    pub fetch: String,
    pub name: String,
    pub is_a_video: bool,
    pub picture: Option<String>,
    pub facts: String,
    pub spoken: String,
    pub delete: ShownButton,
}

impl ShownTimelapse {
    pub(crate) fn of(view: &View) -> Self {
        let session = view.session;
        let most = view.wishes.films.unwrap_or_default();

        let films = Films::of(session, most, view.now, view.seconds_east());
        let choices = TimelapseChoices::of(session);
        let (switch, settings) = choices.map_or_default(|choices| {
            let folded = choices.folds.into_iter().flat_map(|fold| fold.settings);
            let settings = choices
                .first
                .into_iter()
                .chain(folded)
                .map(ShownTimelapseSetting::from)
                .collect();

            (Some(choices.switch.into()), settings)
        });

        Self {
            blank: TimelapseBlank::of(session).map(Into::into),
            head: TimelapseHead::of(session).map(|head| ShownTimelapseHead {
                headline: head.headline,
                tone: head.tone.into(),
                words: head.words,
                trouble: head.trouble,
                rendering: head.rendering.map(|rendering| ShownRendering {
                    words: rendering.words,
                    fraction: rendering.fraction,
                }),
                facts: head
                    .facts
                    .iter()
                    .map(|fact| ShownFact::new(fact.label, fact.value.clone()))
                    .collect(),
                picture: head.picture,
                caption: head.caption,
                buttons: head.deeds.iter().map(|deed| view.deed(deed)).collect(),
            }),
            to_set_up: ToSetUp::of(session).map(|told| ShownToSetUp {
                title: told.title.to_owned(),
                words: told.words.to_owned(),
            }),
            switch,
            settings,
            films: films
                .films
                .iter()
                .map(|film| ShownFilm {
                    path: film.path.to_string(),
                    fetch: film.path.served_at(),
                    name: film.name.clone(),
                    is_a_video: film.is_a_video(),
                    picture: film.picture.clone(),
                    facts: film.in_short.clone(),
                    spoken: film.in_words.clone(),
                    delete: view.button(film.delete()),
                })
                .collect(),
            more_films: counted(films.more),
            films_blank: films.blank.map(Into::into),
        }
    }
}

impl From<TimelapseBlank> for ShownBlank {
    fn from(blank: TimelapseBlank) -> Self {
        Self::new(blank.title, blank.words, blank.can_try_again)
    }
}

impl From<ShownSetting> for ShownTimelapseSetting {
    fn from(shown: ShownSetting) -> Self {
        let knob = match shown.knob {
            SettingKnob::Switch(is_on) => ShownSettingKnob::Switch { is_on },

            SettingKnob::Number { value, scale, unit } => ShownSettingKnob::Number {
                value,
                scale: ShownScale::from_parts(scale, unit),
            },

            SettingKnob::Choice { options, chosen } | SettingKnob::Menu { options, chosen } => {
                ShownSettingKnob::Choice {
                    options,
                    chosen: chosen.map(counted),
                }
            }
        };

        Self {
            setting: shown.setting.to_owned(),
            label: shown.label.to_owned(),
            help: shown.help,
            knob,
            refused: shown.refused,
        }
    }
}
