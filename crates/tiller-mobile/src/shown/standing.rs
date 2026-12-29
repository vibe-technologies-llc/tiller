use tiller_client::{
    Action, CloudflareSignIn, Icon, Place, SigningIn, Stranger, Summary, Tone, Trouble,
    format::sentence,
};
use tiller_link::{LinkError, Standing};

use crate::{ShownButton, ShownOffer, ShownQuestion, ShownTone, connection::View};

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterPlace {
    Home,
    Away,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPlace {
    pub place: PrinterPlace,
    pub label: String,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownOfferedWay {
    pub address: String,
    pub words: String,
    pub take_it: String,
    pub decline_it: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStanding {
    pub title: String,
    pub tone: ShownTone,
    pub headline: String,
    pub words: String,
    pub is_old: bool,
    pub place: Option<ShownPlace>,
    pub offered_away: Option<ShownOfferedWay>,
    pub pass_warning: Option<String>,
    pub sign_out_of_cloudflare: Option<ShownQuestion>,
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
    pub sign_in_at_cloudflare: Option<String>,
}

impl From<Place> for PrinterPlace {
    fn from(place: Place) -> Self {
        match place {
            Place::Home => Self::Home,
            Place::Away => Self::Away,
        }
    }
}

impl ShownPlace {
    fn of(place: Place) -> Self {
        Self {
            place: place.into(),
            label: place.label().to_owned(),
            words: place.sentence().to_owned(),
        }
    }
}

impl ShownStanding {
    pub(crate) fn of(view: &View) -> Self {
        let stop = Action::EmergencyStop;
        let summary = view.session.summary();
        let place = view.standing.place();
        let offered_away = (!view.has_away)
            .then(|| {
                let ways = view.session.ways();
                let away = ways.away.as_deref()?;

                (!ways.leads_away(view.address.host())).then(|| ShownOfferedWay {
                    address: away.to_owned(),
                    words: Place::Away.offer(away),
                    take_it: Place::TAKE_IT.to_owned(),
                    decline_it: Place::DECLINE_IT.to_owned(),
                })
            })
            .flatten();
        let pass_warning = (place == Some(Place::Away))
            .then(|| view.pass.and_then(|pass| pass.warning(view.now)))
            .flatten();
        let sign_out_of_cloudflare = view.pass.is_some().then(|| ShownQuestion {
            title: CloudflareSignIn::out_of(view.name),
            consequence: CloudflareSignIn::FORGOTTEN.to_owned(),
            yes: CloudflareSignIn::SIGN_OUT.to_owned(),
            no: SigningIn::STAY_SIGNED_IN.to_owned(),
            is_provisional: false,
        });

        Self {
            title: view.session.title(view.name),
            tone: summary.tone.into(),
            headline: summary.headline.to_owned(),
            words: summary.words,
            is_old: view.is_old(),
            place: place.map(ShownPlace::of),
            offered_away,
            pass_warning,
            sign_out_of_cloudflare,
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
            sign_in_at_cloudflare: None,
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
                sign_in_at_cloudflare: sign_in_at_cloudflare(view.standing),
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
            sign_in_at_cloudflare: sign_in_at_cloudflare(view.standing),
        })
    }
}

fn sign_in_at_cloudflare(standing: &Standing) -> Option<String> {
    standing
        .problem()
        .is_some_and(LinkError::is_answered_by_signing_in)
        .then(|| CloudflareSignIn::SIGN_IN.to_owned())
}

fn why_nobody_answers(view: &View) -> String {
    let problem = view.standing.problem().map_or_default(|problem| {
        if problem.only_a_sign_in_is_missing() {
            CloudflareSignIn::WANTED.to_owned()
        } else {
            sentence(&problem.to_string())
        }
    });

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
