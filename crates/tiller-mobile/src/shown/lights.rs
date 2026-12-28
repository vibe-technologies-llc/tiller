use tiller_client::{
    LightsBlank, LightsDesk, LightsKnob, LightsSetting, QuickLights, ShownLights as CoreLights,
};

use super::common::ShownBlank;
use crate::{ShownButton, ShownScale, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLights {
    pub blank: Option<ShownBlank>,
    pub now: String,
    pub strips: Vec<ShownLightStrip>,
    pub scenes: Vec<ShownLightScene>,
    pub stages: Vec<ShownLightStage>,
    pub goes_out: String,
    pub draft: Option<ShownLightsDraft>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightStrip {
    pub id: String,
    pub name: String,
    pub about: String,
    pub picture_words: Option<String>,
    pub cells: Vec<String>,
    pub parts: Vec<ShownLightPart>,
    pub is_used: bool,
    pub says: String,
    pub troubles: Vec<String>,
    pub turn: ShownButton,
    pub follow: Option<ShownButton>,
    pub forget: Option<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightPart {
    pub number: String,
    pub name: String,
    pub range: String,
    pub shows: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightScene {
    pub name: String,
    pub about: String,
    pub apply: ShownButton,
    pub delete: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightStage {
    pub title: String,
    pub shows: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightsDraft {
    pub title: String,
    pub pictures: Vec<ShownLightPicture>,
    pub stage: Option<u32>,
    pub progress: Option<f64>,
    pub is_previewed: bool,
    pub news: String,
    pub problem: Option<String>,
    pub first: Vec<ShownLightSetting>,
    pub items: Option<ShownLightItems>,
    pub groups: Vec<ShownLightGroup>,
    pub is_changed: bool,
    pub keep: ShownButton,
    pub discard: ShownButton,
    pub preview: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightPicture {
    pub title: String,
    pub words: Option<String>,
    pub cells: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightItems {
    pub title: String,
    pub words: Option<String>,
    pub rows: Vec<ShownLightItem>,
    pub picked: u32,
    pub can_change: bool,
    pub add_refused: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightItem {
    pub label: String,
    pub note: String,
}
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightGroup {
    pub title: String,
    pub settings: Vec<ShownLightSetting>,
}
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightSetting {
    pub key: String,
    pub label: String,
    pub help: Option<String>,
    pub knob: ShownLightKnob,
}
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ShownLightKnob {
    Text {
        value: String,
        problem: Option<String>,
    },
    Switch {
        is_on: bool,
    },
    Number {
        value: f64,
        scale: ShownScale,
    },
    Slider {
        value: f64,
        scale: ShownScale,
    },
    Choice {
        options: Vec<String>,
        chosen: u32,
    },
    Colour {
        red: u8,
        green: u8,
        blue: u8,
        white: u8,
        typed: String,
        problem: Option<String>,
    },
}

#[allow(clippy::map_unwrap_or, clippy::useless_conversion)]
impl ShownLights {
    pub(crate) fn of(view: &View, width: f64) -> Self {
        let shown = CoreLights::of(view.session);
        let (now, strips, scenes, stages, goes_out) = shown.map_or_else(
            || {
                (
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                )
            },
            |lights| {
                let strips = lights
                    .strips
                    .into_iter()
                    .map(|strip| {
                        let picture = strip.picture;
                        ShownLightStrip {
                            id: strip.strip.clone(),
                            name: strip.name,
                            about: strip.about,
                            picture_words: picture.as_ref().map(|picture| picture.in_words.clone()),
                            cells: picture
                                .as_ref()
                                .map(|picture| {
                                    picture
                                        .laid_out(width)
                                        .cells
                                        .into_iter()
                                        .map(|cell| {
                                            format!(
                                                "#{:02x}{:02x}{:02x}",
                                                cell.colour[0], cell.colour[1], cell.colour[2]
                                            )
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                            parts: picture
                                .map(|picture| {
                                    picture
                                        .parts
                                        .into_iter()
                                        .map(|part| ShownLightPart {
                                            number: part.number,
                                            name: part.name,
                                            range: part.range,
                                            shows: part.shows,
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                            is_used: strip.is_used,
                            says: strip.says,
                            troubles: strip.troubles,
                            turn: view.button(
                                tiller_client::LightsDeed::Turn {
                                    strip: strip.strip.clone(),
                                    is_on: !strip.is_used,
                                }
                                .into(),
                            ),
                            follow: strip.follow.map(|action| view.button(action.into())),
                            forget: strip.forget.map(|action| view.button(action.into())),
                        }
                    })
                    .collect();
                let scenes = lights
                    .scenes
                    .into_iter()
                    .map(|scene| ShownLightScene {
                        name: scene.name,
                        about: scene.about,
                        apply: view.button(scene.apply.into()),
                        delete: view.button(scene.delete.into()),
                    })
                    .collect();
                let stages = lights
                    .stages
                    .into_iter()
                    .map(|stage| ShownLightStage {
                        title: stage.title.to_owned(),
                        shows: stage.shows,
                    })
                    .collect();
                (lights.now, strips, scenes, stages, lights.goes_out)
            },
        );
        Self {
            blank: LightsBlank::of(view.session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            now,
            strips,
            scenes,
            stages,
            goes_out,
            draft: LightsDesk::of(view.session)
                .map(|draft| ShownLightsDraft::of(view, draft, width)),
        }
    }
}

#[allow(clippy::map_unwrap_or, clippy::useless_conversion)]
impl ShownLightsDraft {
    fn of(view: &View, desk: LightsDesk, width: f64) -> Self {
        let setting = |setting: LightsSetting| ShownLightSetting {
            key: setting.key.slug().to_owned(),
            label: setting.label.to_owned(),
            help: setting.help.map(str::to_owned),
            knob: setting.knob.into(),
        };
        let pictures = desk
            .pictures
            .clone()
            .into_iter()
            .map(|picture| ShownLightPicture {
                title: picture.title,
                words: picture
                    .picture
                    .as_ref()
                    .map(|picture| picture.in_words.clone()),
                cells: picture
                    .picture
                    .map(|picture| {
                        picture
                            .laid_out(width)
                            .cells
                            .into_iter()
                            .map(|cell| {
                                format!(
                                    "#{:02x}{:02x}{:02x}",
                                    cell.colour[0], cell.colour[1], cell.colour[2]
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        let preview = desk.preview();
        let problem = desk.problem.clone();
        let items = desk.items.map(|items| ShownLightItems {
            title: items.title.to_owned(),
            words: items.words.map(str::to_owned),
            rows: items
                .rows
                .into_iter()
                .map(|row| ShownLightItem {
                    label: row.label,
                    note: row.note,
                })
                .collect(),
            picked: u32::try_from(items.picked).unwrap_or(u32::MAX),
            can_change: items.can_change,
            add_refused: items.add_refused,
        });
        Self {
            title: desk.title,
            pictures,
            stage: desk.stage.and_then(|stage| u32::try_from(stage).ok()),
            progress: desk.progress,
            is_previewed: desk.is_previewed,
            news: desk.news,
            problem,
            first: desk.first.clone().into_iter().map(&setting).collect(),
            items,
            groups: desk
                .groups
                .clone()
                .into_iter()
                .map(|group| ShownLightGroup {
                    title: group.title,
                    settings: group.settings.into_iter().map(&setting).collect(),
                })
                .collect(),
            is_changed: desk.is_changed,
            keep: view.button(LightsDesk::keep()),
            discard: view.button(tiller_client::LightsDeed::Keep.into()),
            preview: view.button(preview),
        }
    }
}

impl From<LightsKnob> for ShownLightKnob {
    fn from(knob: LightsKnob) -> Self {
        match knob {
            LightsKnob::Text { text, problem } => Self::Text {
                value: text,
                problem,
            },
            LightsKnob::Switch(is_on) => Self::Switch { is_on },
            LightsKnob::Number { value, scale, unit } => Self::Number {
                value,
                scale: ShownScale::from_parts(scale, unit),
            },
            LightsKnob::Slider { value, scale, unit } => Self::Slider {
                value,
                scale: ShownScale::from_parts(scale, unit),
            },
            LightsKnob::Choice { options, chosen } => Self::Choice {
                options,
                chosen: u32::try_from(chosen).unwrap_or(u32::MAX),
            },
            LightsKnob::Colour(colour) => Self::Colour {
                red: colour.colour.red,
                green: colour.colour.green,
                blue: colour.colour.blue,
                white: colour.colour.white,
                typed: colour.typed.text,
                problem: colour.typed.problem.map(str::to_owned),
            },
        }
    }
}

#[allow(clippy::useless_conversion)]
pub(crate) fn quick_lights(view: &View) -> Option<ShownQuickLights> {
    QuickLights::of(view.session).map(|quick| {
        let strips = quick
            .strips
            .into_iter()
            .map(|strip| {
                let is_used = strip.is_used;
                let id = strip.strip.clone();
                let turn = strip.turned(!is_used);
                let follow = strip.follow;
                let name = strip.name;
                ShownQuickStrip {
                    id,
                    name,
                    is_used,
                    turn: view.button(turn.into()),
                    follow: follow.map(|action| view.button(action.into())),
                }
            })
            .collect();
        let scenes = quick
            .scenes
            .into_iter()
            .map(|scene| ShownQuickScene {
                name: scene.name,
                apply: view.button(scene.apply.into()),
            })
            .collect();
        ShownQuickLights { strips, scenes }
    })
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickLights {
    pub strips: Vec<ShownQuickStrip>,
    pub scenes: Vec<ShownQuickScene>,
}
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickStrip {
    pub id: String,
    pub name: String,
    pub is_used: bool,
    pub turn: ShownButton,
    pub follow: Option<ShownButton>,
}
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickScene {
    pub name: String,
    pub apply: ShownButton,
}
