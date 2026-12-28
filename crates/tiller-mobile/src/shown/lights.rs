use tiller_client::{
    Action, ColourKnob, Lamp, LightsBlank, LightsDeed, LightsDesk, LightsKnob, LightsSetting,
    QuickLights, SceneRow, Session, ShownLights as CoreLights, StageRow, StripCard, StripPicture,
    Tint,
};

use super::common::ShownBlank;
use crate::{
    PrinterAction, PrinterLightsKey, PrinterLightsSubject, PrinterTint, ShownButton, ShownChannel,
    ShownScale, connection::View,
};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLights {
    pub blank: Option<ShownBlank>,
    pub try_again: String,
    pub now: String,
    pub strips: Vec<ShownLightStrip>,
    pub lasts: String,
    pub scenes: ShownLightScenes,
    pub stages: ShownLightStages,
    pub draft: Option<ShownLightsDraft>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightStrip {
    pub id: String,
    pub name: String,
    pub about: String,
    pub picture: Option<ShownStripPicture>,
    pub is_used: bool,
    pub switch: ShownButton,
    pub says: String,
    pub troubles: Vec<String>,
    pub follow: Option<ShownButton>,
    pub forget: Option<ShownButton>,
    pub colours: String,
    pub press_refused: Option<String>,
    pub where_label: String,
    pub targets: Vec<ShownLightTarget>,
    pub typed_label: String,
    pub show_typed: String,
    pub set_up: String,
    pub set_up_spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightTarget {
    pub label: String,
    pub tints: Vec<ShownLightPress>,
    pub dark: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightPress {
    pub button: ShownButton,
    pub glow: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStripPicture {
    pub words: String,
    pub note: Option<String>,
    pub parts: Vec<ShownLightPart>,
    pub height: f64,
    pub side: f64,
    pub cells: Vec<ShownLightCell>,
    pub marks: Vec<ShownLightMark>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightCell {
    pub x: f64,
    pub y: f64,
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightMark {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightPart {
    pub number: String,
    pub name: String,
    pub range: String,
    pub shows: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightScenes {
    pub title: String,
    pub none_words: Option<String>,
    pub rows: Vec<ShownLightScene>,
    pub new_scene: String,
    pub new_refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightScene {
    pub name: String,
    pub about: String,
    pub glow: Option<String>,
    pub show: ShownButton,
    pub show_spoken: String,
    pub change: String,
    pub change_spoken: String,
    pub subject: PrinterLightsSubject,
    pub delete: ShownButton,
    pub delete_spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightStages {
    pub title: String,
    pub rows: Vec<ShownLightStage>,
    pub goes_out: String,
    pub change: String,
    pub change_spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightStage {
    pub title: String,
    pub shows: String,
    pub glow: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightsDraft {
    pub title: String,
    pub leave: String,
    pub picture_title: String,
    pub settings_title: String,
    pub stage_label: String,
    pub stages: Vec<String>,
    pub stage: Option<u32>,
    pub progress: Option<ShownLightProgress>,
    pub pictures: Vec<ShownLightPicture>,
    pub is_previewed: bool,
    pub news: String,
    pub problem: Option<String>,
    pub first: Vec<ShownLightSetting>,
    pub items: Option<ShownLightItems>,
    pub groups: Vec<ShownLightGroup>,
    pub is_changed: bool,
    pub keep: ShownButton,
    pub preview: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightProgress {
    pub label: String,
    pub value: f64,
    pub shown: String,
    pub scale: ShownScale,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightPicture {
    pub title: Option<String>,
    pub picture: Option<ShownStripPicture>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightItems {
    pub title: String,
    pub words: Option<String>,
    pub rows: Vec<ShownLightItem>,
    pub picked: u32,
    pub can_change: bool,
    pub add: String,
    pub add_refused: Option<String>,
    pub remove: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightItem {
    pub label: String,
    pub note: String,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightGroup {
    pub title: String,
    pub settings: Vec<ShownLightSetting>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightSetting {
    pub key: PrinterLightsKey,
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
        shown: String,
        scale: ShownScale,
    },
    Slider {
        value: f64,
        shown: String,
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
        words: String,
        glow: Option<String>,
        typed_label: String,
        typed: String,
        problem: Option<String>,
        tints: Vec<ShownLightTint>,
        channels: Vec<ShownLightLevel>,
        scale: ShownScale,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLightTint {
    pub tint: PrinterTint,
    pub label: String,
    pub glow: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightLevel {
    pub channel: ShownChannel,
    pub label: String,
    pub level: f64,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterTypedLight {
    Fits { action: PrinterAction },
    Misfit { words: String },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickLights {
    pub title: String,
    pub page: String,
    pub scenes_label: String,
    pub strips: Vec<ShownQuickStrip>,
    pub scenes: Vec<ShownQuickScene>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickStrip {
    pub id: String,
    pub name: String,
    pub is_used: bool,
    pub switch: ShownButton,
    pub follow: Option<ShownButton>,
    pub follow_spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQuickScene {
    pub glow: Option<String>,
    pub show: ShownButton,
}

impl ShownLights {
    pub(crate) fn of(view: &View, width: f64) -> Self {
        let lights = CoreLights::of(view.session);
        let (now, strips, scenes, new_refused, stages, goes_out) = match lights {
            Some(lights) => (
                lights.now,
                lights
                    .strips
                    .iter()
                    .map(|strip| ShownLightStrip::of(view, strip, width))
                    .collect(),
                lights
                    .scenes
                    .into_iter()
                    .map(|scene| ShownLightScene::of(view, scene))
                    .collect::<Vec<_>>(),
                lights.new_scene_refused,
                lights.stages.into_iter().map(ShownLightStage::of).collect(),
                lights.goes_out,
            ),

            None => (
                String::new(),
                Vec::new(),
                Vec::new(),
                None,
                Vec::new(),
                String::new(),
            ),
        };

        Self {
            blank: LightsBlank::of(view.session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            try_again: LightsBlank::TRY_AGAIN.to_owned(),
            now,
            strips,
            lasts: CoreLights::LASTS.to_owned(),
            scenes: ShownLightScenes {
                title: CoreLights::SCENES.to_owned(),
                none_words: scenes.is_empty().then(|| CoreLights::NO_SCENES.to_owned()),
                rows: scenes,
                new_scene: CoreLights::NEW_SCENE.to_owned(),
                new_refused,
            },
            stages: ShownLightStages {
                title: CoreLights::STAGES.to_owned(),
                rows: stages,
                goes_out,
                change: CoreLights::CHANGE.to_owned(),
                change_spoken: format!("{}: {}", CoreLights::STAGES, CoreLights::CHANGE),
            },
            draft: LightsDesk::of(view.session).map(|desk| ShownLightsDraft::of(view, desk, width)),
        }
    }
}

impl ShownLightStrip {
    fn of(view: &View, card: &StripCard, width: f64) -> Self {
        let targets = card
            .targets
            .iter()
            .enumerate()
            .map(|(at, target)| ShownLightTarget {
                label: target.label.clone(),
                tints: Tint::ALL
                    .into_iter()
                    .map(|tint| ShownLightPress {
                        button: view.labelled(tint.label(), card.tinted(at, tint)),
                        glow: hex(tint.glow()),
                    })
                    .collect(),
                dark: view.labelled(StripCard::DARK, card.darkened(at)),
            })
            .collect();

        Self {
            id: card.strip.clone(),
            name: card.name.clone(),
            about: card.about.clone(),
            picture: card
                .picture
                .as_ref()
                .map(|picture| ShownStripPicture::of(picture, width)),
            is_used: card.is_used,
            switch: view.labelled(StripCard::SWITCH, card.turned(!card.is_used)),
            says: card.says.clone(),
            troubles: card.troubles.clone(),
            follow: card.follow.clone().map(|action| view.button(action)),
            forget: card.forget.clone().map(|action| view.button(action)),
            colours: StripCard::COLOUR.to_owned(),
            press_refused: card.press_refused.clone(),
            where_label: StripCard::WHERE.to_owned(),
            targets,
            typed_label: StripCard::TYPED.to_owned(),
            show_typed: StripCard::SHOW_TYPED.to_owned(),
            set_up: StripCard::SET_UP.to_owned(),
            set_up_spoken: format!("{} {}", StripCard::SET_UP, card.name),
        }
    }
}

impl ShownStripPicture {
    fn of(picture: &StripPicture, width: f64) -> Self {
        let drawn = picture.laid_out(width);

        Self {
            words: picture.in_words.clone(),
            note: picture.note.clone(),
            parts: picture
                .parts
                .iter()
                .map(|part| ShownLightPart {
                    number: part.number.clone(),
                    name: part.name.clone(),
                    range: part.range.clone(),
                    shows: part.shows.clone(),
                })
                .collect(),
            height: drawn.height,
            side: drawn.side,
            cells: drawn
                .cells
                .into_iter()
                .map(|cell| ShownLightCell {
                    x: cell.x,
                    y: cell.y,
                    colour: hex(cell.colour),
                })
                .collect(),
            marks: drawn
                .marks
                .into_iter()
                .map(|mark| ShownLightMark {
                    x: mark.x,
                    y: mark.y,
                    width: mark.width,
                    label: mark.label,
                })
                .collect(),
        }
    }
}

impl ShownLightScene {
    fn of(view: &View, scene: SceneRow) -> Self {
        let spoken = |does: &str| format!("{does} {}", scene.name);

        Self {
            about: scene.about.clone(),
            glow: scene.glow.map(hex),
            show: view.labelled(CoreLights::SHOW, scene.apply.clone()),
            show_spoken: spoken(CoreLights::SHOW),
            change: CoreLights::CHANGE.to_owned(),
            change_spoken: spoken(CoreLights::CHANGE),
            subject: scene.change.clone().into(),
            delete: view.button(scene.delete.clone()),
            delete_spoken: spoken(CoreLights::DELETE),
            name: scene.name,
        }
    }
}

impl ShownLightStage {
    fn of(stage: StageRow) -> Self {
        Self {
            title: stage.title.to_owned(),
            shows: stage.shows,
            glow: stage.glow.map(hex),
        }
    }
}

impl ShownLightsDraft {
    fn of(view: &View, desk: LightsDesk, width: f64) -> Self {
        let preview = desk.preview();
        let leave = if desk.is_changed {
            LightsDesk::DISCARD
        } else {
            LightsDesk::BACK
        };
        let is_of_several = desk.pictures.len() > 1;

        let pictures = desk
            .pictures
            .into_iter()
            .map(|titled| ShownLightPicture {
                title: is_of_several.then_some(titled.title),
                picture: titled
                    .picture
                    .map(|picture| ShownStripPicture::of(&picture, width)),
            })
            .collect();
        let items = desk.items.map(|items| ShownLightItems {
            title: items.title.to_owned(),
            words: items.words.map(str::to_owned),
            picked: u32::try_from(items.picked).unwrap_or(u32::MAX),
            can_change: items.can_change,
            add: LightsDesk::ADD.to_owned(),
            add_refused: items.add_refused,
            remove: (items.can_change && !items.rows.is_empty())
                .then(|| LightsDesk::REMOVE.to_owned()),
            rows: items
                .rows
                .into_iter()
                .map(|row| ShownLightItem {
                    words: row.in_words(),
                    label: row.label,
                    note: row.note,
                })
                .collect(),
        });

        Self {
            title: desk.title,
            leave: leave.to_owned(),
            picture_title: LightsDesk::PICTURE.to_owned(),
            settings_title: LightsDesk::SETTINGS.to_owned(),
            stage_label: LightsDesk::STAGE.to_owned(),
            stages: LightsDesk::stages(),
            stage: desk.stage.and_then(|stage| u32::try_from(stage).ok()),
            progress: desk.progress.map(|value| {
                let scale = ShownScale::from_parts(LightsDesk::PROGRESS_SCALE, Lamp::UNIT);

                ShownLightProgress {
                    label: LightsDesk::PROGRESS.to_owned(),
                    value,
                    shown: scale.show(value, LightsDesk::PROGRESS_SCALE),
                    scale,
                }
            }),
            pictures,
            is_previewed: desk.is_previewed,
            news: desk.news,
            problem: desk.problem,
            first: desk.first.into_iter().map(ShownLightSetting::of).collect(),
            items,
            groups: desk
                .groups
                .into_iter()
                .map(|group| ShownLightGroup {
                    title: group.title,
                    settings: group
                        .settings
                        .into_iter()
                        .map(ShownLightSetting::of)
                        .collect(),
                })
                .collect(),
            is_changed: desk.is_changed,
            keep: view.button(LightsDesk::keep()),
            preview: view.button(preview),
        }
    }
}

impl ShownLightSetting {
    fn of(setting: LightsSetting) -> Self {
        Self {
            key: setting.key.into(),
            label: setting.label.to_owned(),
            help: setting.help.map(str::to_owned),
            knob: setting.knob.into(),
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

            LightsKnob::Number { value, scale, unit } => {
                let shown_scale = ShownScale::from_parts(scale, unit);

                Self::Number {
                    value,
                    shown: shown_scale.show(value, scale),
                    scale: shown_scale,
                }
            }

            LightsKnob::Slider { value, scale, unit } => {
                let shown_scale = ShownScale::from_parts(scale, unit);

                Self::Slider {
                    value,
                    shown: shown_scale.show(value, scale),
                    scale: shown_scale,
                }
            }

            LightsKnob::Choice { options, chosen } => Self::Choice {
                options,
                chosen: u32::try_from(chosen).unwrap_or(u32::MAX),
            },
            LightsKnob::Colour(knob) => colour_knob(&knob),
        }
    }
}

fn colour_knob(knob: &ColourKnob) -> ShownLightKnob {
    ShownLightKnob::Colour {
        red: knob.colour.red,
        green: knob.colour.green,
        blue: knob.colour.blue,
        white: knob.colour.white,
        words: knob.in_words(),
        glow: knob.glow().map(hex),
        typed_label: ColourKnob::HEXADECIMAL.to_owned(),
        typed: knob.typed.text.clone(),
        problem: knob.typed.problem.map(str::to_owned),
        tints: Tint::ALL
            .into_iter()
            .map(|tint| ShownLightTint {
                tint: tint.into(),
                label: tint.label().to_owned(),
                glow: hex(tint.glow()),
            })
            .collect(),
        channels: knob
            .channels()
            .iter()
            .map(|channel| ShownLightLevel {
                channel: (*channel).into(),
                label: channel.label().to_owned(),
                level: knob.level_of(*channel),
            })
            .collect(),
        scale: ShownScale::from_parts(ColourKnob::SCALE, ""),
    }
}

impl PrinterTypedLight {
    pub(crate) fn of(session: &Session, strip: &str, target: u32, text: &str) -> Option<Self> {
        let lights = CoreLights::of(session)?;
        let card = lights.strips.iter().find(|card| card.strip == strip)?;
        let target = usize::try_from(target).unwrap_or(usize::MAX);

        Some(match card.typed(target, text) {
            Ok(action) => Self::Fits {
                action: action.into(),
            },
            Err(words) => Self::Misfit {
                words: words.to_owned(),
            },
        })
    }
}

pub(crate) fn quick_lights(view: &View) -> Option<ShownQuickLights> {
    let quick = QuickLights::of(view.session)?;

    let strips = quick
        .strips
        .into_iter()
        .map(|strip| {
            let turn: Action = strip.turned(!strip.is_used);
            let name = strip.name;

            ShownQuickStrip {
                switch: view.button(turn),
                follow: strip.follow.map(|action| view.button(action)),
                follow_spoken: format!("{name}: {}", LightsDeed::FOLLOW),
                is_used: strip.is_used,
                id: strip.strip,
                name,
            }
        })
        .collect();
    let scenes = quick
        .scenes
        .into_iter()
        .map(|scene| ShownQuickScene {
            glow: scene.glow.map(hex),
            show: view.button(scene.apply),
        })
        .collect();

    Some(ShownQuickLights {
        title: QuickLights::TITLE.to_owned(),
        page: QuickLights::PAGE.to_owned(),
        scenes_label: CoreLights::SCENES.to_owned(),
        strips,
        scenes,
    })
}

fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02x}{green:02x}{blue:02x}")
}
