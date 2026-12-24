use tiller_protocol::{
    calls::lights::LightsStatus,
    lights::{LightPart, LightsError, Look, MOST_PARTS, Rgbw, Shows},
};

use super::{
    ColourKnob, LightsDeed, LightsEdit, LightsKey, LightsKnob, LightsReason, ShownLights,
    StripPicture,
    card::{WAITS_FOR_THE_HEAT, waits_for_the_heat},
    draft::{ALWAYS_THE_SAME, AS_THE_PRINT, Draft, Edited, ITS_OWN},
    picture::range_in_words,
    words::{
        EVERY_LOOK, EVERY_STAGE, fit_to_read, has_a_background, has_a_colour, has_progress,
        look_in_words, look_name, moves, name_of_a_strip, stage_name, strip_called, while_at,
    },
};
use crate::{Action, Scale, Session};

const PERCENT: Scale = Scale {
    lowest: 1.0,
    highest: 100.0,
    step: 1.0,
    decimals: 0,
};
const MINUTES: Scale = Scale {
    lowest: 0.0,
    highest: 10_080.0,
    step: 5.0,
    decimals: 0,
};
const LONGEST_KNOWN: u32 = 10_000;

#[derive(Clone, Debug, PartialEq)]
pub struct LightsDesk {
    pub title: String,
    pub pictures: Vec<TitledPicture>,
    pub stage: Option<usize>,
    pub progress: Option<f64>,
    pub is_previewed: bool,
    pub news: String,
    pub problem: Option<String>,
    pub first: Vec<LightsSetting>,
    pub items: Option<LightsItems>,
    pub groups: Vec<LightsGroup>,
    pub is_changed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TitledPicture {
    pub title: String,
    pub picture: Option<StripPicture>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightsItems {
    pub title: &'static str,
    pub words: Option<&'static str>,
    pub rows: Vec<LightsItem>,
    pub picked: usize,
    pub can_change: bool,
    pub add_refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightsItem {
    pub label: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LightsGroup {
    pub title: String,
    pub settings: Vec<LightsSetting>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LightsSetting {
    pub key: LightsKey,
    pub label: &'static str,
    pub help: Option<&'static str>,
    pub knob: LightsKnob,
}

impl LightsDesk {
    pub const SETTINGS: &str = "Settings";
    pub const PICTURE: &str = "How it will look";
    pub const STAGE: &str = "Stage of the print";
    pub const PROGRESS: &str = "How far it is";
    pub const PROGRESS_SCALE: Scale = Scale {
        lowest: 0.0,
        ..PERCENT
    };
    pub const ADD: &str = "Add a part";
    pub const REMOVE: &str = "Remove this part";
    pub const BACK: &str = "All lights";
    pub const DISCARD: &str = "Discard";

    pub fn of(session: &Session) -> Option<Self> {
        let lights = session.lights();
        let draft = lights.draft()?;
        let status = lights.status()?;

        let is_a_scene = matches!(draft.edited, Edited::Scene { .. });

        Some(Self {
            title: title(draft, status),
            pictures: pictures(draft, status),
            stage: (!is_a_scene)
                .then(|| {
                    EVERY_STAGE
                        .iter()
                        .position(|stage| *stage == draft.shows.stage)
                })
                .flatten(),
            progress: (!is_a_scene && has_progress(draft.shows.stage))
                .then_some(draft.shows.progress * 100.0),
            is_previewed: lights.trial().is_wanted(),
            news: news(session, draft, status),
            problem: problem(draft),
            first: first_settings(draft),
            items: items(draft, status),
            groups: groups(draft, status),
            is_changed: draft.is_changed(),
        })
    }

    pub fn stages() -> Vec<String> {
        EVERY_STAGE
            .into_iter()
            .map(|stage| stage_name(stage).to_owned())
            .collect()
    }

    pub fn stage_at(at: usize) -> Option<LightsEdit> {
        EVERY_STAGE.get(at).copied().map(LightsEdit::Stage)
    }

    pub fn preview(&self) -> Action {
        if self.is_previewed {
            LightsDeed::EndPreview.into()
        } else {
            LightsDeed::Preview.into()
        }
    }

    pub fn keep() -> Action {
        LightsDeed::Keep.into()
    }
}

fn title(draft: &Draft, status: &LightsStatus) -> String {
    match &draft.edited {
        Edited::Strip { strip, .. } => {
            let name = name_of_a_strip(status, strip);

            format!("Set up {name}")
        }

        Edited::Stages { .. } => ShownLights::STAGES.to_owned(),

        Edited::Scene {
            instead_of: Some(name),
            ..
        } => format!("Scene {}", fit_to_read(name)),

        Edited::Scene {
            instead_of: None, ..
        } => ShownLights::NEW_SCENE.to_owned(),
    }
}

fn pictures(draft: &Draft, status: &LightsStatus) -> Vec<TitledPicture> {
    draft
        .shown_on(status)
        .into_iter()
        .map(|drawn| {
            let strip = strip_called(status, &drawn.strip);

            TitledPicture {
                title: name_of_a_strip(status, &drawn.strip),
                picture: StripPicture::of_a_draft(
                    &drawn.settings,
                    &drawn.looks,
                    draft.shows,
                    strip.and_then(|strip| strip.leds),
                ),
            }
        })
        .collect()
}

fn news(session: &Session, draft: &Draft, status: &LightsStatus) -> String {
    let lights = session.lights();
    let trial = lights.trial();

    if draft.is_being_kept {
        return "Keeping it".to_owned();
    }

    if trial.is_seen() {
        return if draft.picture_is_unfit().is_some() {
            "The lights show the last preview that made sense.".to_owned()
        } else {
            let waits = status
                .strips
                .iter()
                .any(|strip| trial.is_ours(&strip.strip) && waits_for_the_heat(session, strip));

            format!(
                "The lights show this now. It ends by itself 20 seconds after your last change.{}",
                if waits { WAITS_FOR_THE_HEAT } else { "" }
            )
        };
    }

    if trial.is_wanted() {
        return "Starting the preview".to_owned();
    }

    if let Some(end) = lights.trial_end() {
        return end.in_words();
    }

    if draft.was_changed_elsewhere(status) {
        return "Somebody else changed this meanwhile. Keeping yours replaces theirs.".to_owned();
    }

    if draft.is_changed() {
        "Nothing is kept until you say so.".to_owned()
    } else {
        "Change something and see here how it will look. Nothing is kept until you say so."
            .to_owned()
    }
}

fn problem(draft: &Draft) -> Option<String> {
    draft
        .unfit()
        .filter(|reason| {
            draft.is_changed() || *reason != LightsReason::Unfit(LightsError::NameMissing)
        })
        .map(|reason| reason.to_string())
}

fn first_settings(draft: &Draft) -> Vec<LightsSetting> {
    match &draft.edited {
        Edited::Strip { settings, .. } => vec![
            slider(LightsKey::Brightness, "Brightness", settings.brightness),
            LightsSetting::new(
                LightsKey::Reversed,
                "Bars begin at the other end",
                LightsKnob::Switch(settings.is_reversed),
            ),
        ],

        Edited::Stages {
            goes_out_after_minutes,
            ..
        } => vec![
            LightsSetting::new(
                LightsKey::GoesOutAfter,
                "Goes out after a print",
                LightsKnob::Number {
                    value: f64::from(*goes_out_after_minutes),
                    scale: MINUTES,
                    unit: "min",
                },
            )
            .with_help("0 leaves it on until the next print."),
        ],

        Edited::Scene { name, .. } => vec![LightsSetting::new(
            LightsKey::SceneName,
            "Name",
            LightsKnob::Text {
                text: name.clone(),
                problem: None,
            },
        )],
    }
}

fn items(draft: &Draft, status: &LightsStatus) -> Option<LightsItems> {
    match &draft.edited {
        Edited::Strip { settings, .. } => Some(LightsItems {
            title: "Parts",
            words: settings.parts.is_empty().then_some(
                "The whole strip shows the print. Divide it, and each part can show something of \
                 its own.",
            ),
            rows: settings
                .parts
                .iter()
                .map(|part| LightsItem {
                    label: fit_to_read(&part.name),
                    note: range_in_words(part.first, part.last),
                })
                .collect(),
            picked: draft.picked,
            can_change: true,
            add_refused: (!draft.can_add_a_part())
                .then(|| format!("A strip has {MOST_PARTS} parts at most")),
        }),

        Edited::Stages { .. } => None,

        Edited::Scene { targets, .. } => Some(LightsItems {
            title: "What it lights",
            words: None,
            rows: targets
                .iter()
                .map(|target| {
                    let strip = name_of_a_strip(status, &target.strip);

                    LightsItem {
                        label: match &target.part {
                            Some(part) => format!("{strip}, {}", fit_to_read(part)),
                            None => strip,
                        },
                        note: target
                            .look
                            .map_or_else(|| "left as it is".to_owned(), look_in_words),
                    }
                })
                .collect(),
            picked: draft.picked,
            can_change: false,
            add_refused: None,
        }),
    }
}

fn groups(draft: &Draft, status: &LightsStatus) -> Vec<LightsGroup> {
    let has_white = draft.has_white(status);
    let mut groups = Vec::new();

    match &draft.edited {
        Edited::Strip { strip, .. } => {
            let Some(part) = draft.part() else {
                return groups;
            };
            let leds = strip_called(status, strip).and_then(|strip| strip.leds);

            groups.push(LightsGroup {
                title: fit_to_read(&part.name),
                settings: part_settings(part, leds),
            });

            if let Some(look) = draft.look() {
                groups.push(LightsGroup {
                    title: if part.always.is_some() {
                        "Always".to_owned()
                    } else {
                        while_at(draft.shows.stage).to_owned()
                    },
                    settings: look_settings(look, draft, has_white),
                });
            }
        }

        Edited::Stages { looks, .. } => {
            groups.push(LightsGroup {
                title: while_at(draft.shows.stage).to_owned(),
                settings: look_settings(looks.of(draft.shows.stage), draft, has_white),
            });
        }

        Edited::Scene { targets, .. } => {
            let Some(target) = targets.get(draft.picked) else {
                return groups;
            };

            let mut settings = vec![LightsSetting::new(
                LightsKey::InTheScene,
                "Part of the scene",
                LightsKnob::Switch(target.look.is_some()),
            )];

            settings.extend(
                target
                    .look
                    .into_iter()
                    .flat_map(|look| look_settings(look, draft, has_white)),
            );
            groups.push(LightsGroup {
                title: items(draft, status)
                    .and_then(|items| items.rows.into_iter().nth(draft.picked))
                    .map_or_default(|row| row.label),
                settings,
            });
        }
    }

    groups
}

fn part_settings(part: &LightPart, leds: Option<u32>) -> Vec<LightsSetting> {
    let numbered = Scale {
        lowest: 1.0,
        highest: f64::from(leds.unwrap_or(LONGEST_KNOWN).max(part.last).max(part.first)),
        step: 1.0,
        decimals: 0,
    };
    let number = |value: u32| LightsKnob::Number {
        value: f64::from(value),
        scale: numbered,
        unit: "",
    };
    let shows = if part.always.is_some() {
        ALWAYS_THE_SAME
    } else if part.looks.is_some() {
        ITS_OWN
    } else {
        AS_THE_PRINT
    };

    vec![
        LightsSetting::new(
            LightsKey::PartName,
            "Name",
            LightsKnob::Text {
                text: part.name.clone(),
                problem: None,
            },
        ),
        LightsSetting::new(LightsKey::PartFirst, "First light", number(part.first)),
        LightsSetting::new(LightsKey::PartLast, "Last light", number(part.last)),
        slider(
            LightsKey::PartBrightness,
            "Brightness of this part",
            part.brightness,
        ),
        LightsSetting::new(
            LightsKey::PartReversed,
            "Its bars begin at the other end",
            LightsKnob::Switch(part.is_reversed),
        ),
        LightsSetting::new(
            LightsKey::PartShows,
            "What it shows",
            LightsKnob::Choice {
                options: ["The print", "Always the same", "Its own for each stage"]
                    .map(str::to_owned)
                    .into(),
                chosen: shows,
            },
        ),
    ]
}

fn look_settings(look: Look, draft: &Draft, has_white: bool) -> Vec<LightsSetting> {
    let colour = |key, label, colour| {
        LightsSetting::new(
            key,
            label,
            LightsKnob::Colour(ColourKnob::new(
                colour,
                has_white,
                draft.typed.get(&key).map(String::as_str),
            )),
        )
    };

    let mut shows = LightsSetting::new(
        LightsKey::Shows,
        "Light",
        LightsKnob::Choice {
            options: EVERY_LOOK.map(|look| look_name(look).to_owned()).into(),
            chosen: EVERY_LOOK
                .iter()
                .position(|known| *known == look.shows)
                .unwrap_or_default(),
        },
    );

    if look.shows == Shows::Bar {
        shows = shows.with_help("Fills as the printer heats, and as the print goes on.");
    } else if moves(look.shows) {
        shows = shows.with_help("Moves on a WLED. On the printer's board it stands still.");
    }

    let mut settings = vec![shows];

    if has_a_colour(look.shows) {
        settings.push(colour(LightsKey::Colour, "Colour", look.color));
    }

    if has_a_background(look.shows) {
        settings.push(colour(LightsKey::Background, "Behind it", look.background));
    }

    settings
}

fn slider(key: LightsKey, label: &'static str, percent: u8) -> LightsSetting {
    LightsSetting::new(
        key,
        label,
        LightsKnob::Slider {
            value: f64::from(percent),
            scale: PERCENT,
            unit: "%",
        },
    )
}

impl LightsItem {
    pub fn in_words(&self) -> String {
        format!("{}: {}", self.label, self.note)
    }
}

impl LightsSetting {
    pub fn for_show() -> Vec<Self> {
        let orange = Rgbw::rgb(255, 136, 0);
        let colour =
            |has_white, typed| LightsKnob::Colour(ColourKnob::new(orange, has_white, typed));

        vec![
            slider(LightsKey::Brightness, "Brightness", 60),
            Self::new(LightsKey::Colour, "Colour", colour(false, None)),
            Self::new(
                LightsKey::Background,
                "With white, and typed wrong",
                colour(true, Some("#ff88")),
            ),
        ]
    }

    fn new(key: LightsKey, label: &'static str, knob: LightsKnob) -> Self {
        Self {
            key,
            label,
            help: None,
            knob,
        }
    }

    fn with_help(self, help: &'static str) -> Self {
        Self {
            help: Some(help),
            ..self
        }
    }
}
