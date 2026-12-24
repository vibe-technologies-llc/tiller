use tiller_client::{Action, Icon, Stranger, Summary, Tone, Trouble, format::sentence};
use tiller_link::{LinkError, Standing};

use crate::{ShownButton, ShownOffer, ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStanding {
    pub title: String,
    pub tone: ShownTone,
    pub headline: String,
    pub words: String,
    pub is_old: bool,
    pub banner: Option<ShownBanner>,
    pub emergency_stop: ShownOffer,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownBanner {
    pub tone: ShownTone,
    pub icon: String,
    pub headline: String,
    pub explanation: Option<String>,
    pub klippers_words: Option<String>,
    pub age: Option<String>,
    pub remedies: Vec<ShownButton>,
    pub try_now: Option<ShownOffer>,
    pub same_printer: Option<ShownOffer>,
}

impl ShownStanding {
    pub(crate) fn of(view: &View) -> Self {
        let stop = Action::EmergencyStop;
        let summary = view.session.summary();

        Self {
            title: view.session.title(view.name),
            tone: summary.tone.into(),
            headline: summary.headline.to_owned(),
            words: summary.words,
            is_old: view.is_old(),
            banner: ShownBanner::of(view),
            emergency_stop: ShownOffer::of(stop.label(), &view.session.offer(&stop)),
        }
    }
}

impl ShownBanner {
    fn of(view: &View) -> Option<Self> {
        if let Some(banner) = Self::of_a_stranger(view) {
            return Some(banner);
        }

        let trouble = Trouble::over(view.standing.line(), view.session)?;

        let bare = Self {
            tone: trouble.tone().into(),
            icon: trouble.icon().name().to_owned(),
            headline: trouble.headline(view.name),
            explanation: None,
            klippers_words: None,
            age: None,
            remedies: Vec::new(),
            try_now: None,
            same_printer: None,
        };
        let age = view
            .old_since()
            .map(|since| Trouble::age_of_what_is_shown(since, view.now));

        Some(match trouble {
            Trouble::Reaching => bare,

            Trouble::Parted { parting, is_gone } => Self {
                explanation: Some(parting.words().to_owned()),
                try_now: is_gone.then(|| try_now(view.standing)),
                ..bare
            },

            Trouble::Away => Self {
                explanation: Some(why_nobody_answers(view)),
                age,
                try_now: Some(try_now(view.standing)),
                ..bare
            },

            Trouble::Klipper(Summary {
                words,
                advice,
                remedies,
                ..
            }) => Self {
                explanation: written(advice),
                klippers_words: written(&words),
                age,
                remedies: remedies
                    .iter()
                    .map(|remedy| view.button(remedy.clone()))
                    .collect(),
                ..bare
            },
        })
    }

    fn of_a_stranger(view: &View) -> Option<Self> {
        let (address, stranger) = view.standing.problem().and_then(LinkError::stranger)?;

        let words = stranger.words(view.name, &address.to_string());

        Some(Self {
            tone: Tone::Warning.into(),
            icon: Icon::Warning.name().to_owned(),
            headline: Stranger::headline(view.name),
            explanation: Some(format!("{words} {}", next_attempt(view))),
            klippers_words: None,
            age: view
                .old_since()
                .map(|since| Trouble::age_of_what_is_shown(since, view.now)),
            remedies: Vec::new(),
            try_now: Some(try_now(view.standing)),
            same_printer: Some(ShownOffer {
                label: Stranger::IT_IS_THE_SAME.to_owned(),
                refused: None,
                question: None,
            }),
        })
    }
}

fn why_nobody_answers(view: &View) -> String {
    let problem = view
        .standing
        .problem()
        .map_or_default(|problem| sentence(&problem.to_string()));

    format!("{problem} {}", next_attempt(view))
}

fn next_attempt(view: &View) -> String {
    let until = match view.standing {
        Standing::Waiting { until, .. } => Some(*until),
        Standing::Connecting { .. } | Standing::Connected(_) | Standing::Closed => None,
    };

    Trouble::next_attempt(until, view.now)
}

fn try_now(standing: &Standing) -> ShownOffer {
    let is_trying = matches!(standing, Standing::Connecting { .. });

    ShownOffer {
        label: Trouble::TRY_NOW.to_owned(),
        refused: is_trying.then(|| Trouble::ALREADY_TRYING.to_owned()),
        question: None,
    }
}

fn written(words: &str) -> Option<String> {
    (!words.is_empty()).then(|| words.to_owned())
}
