use tiller_client::{LightsBlank, ShownLights as CoreLights};

use super::common::ShownBlank;
use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLights {
    pub blank: Option<ShownBlank>,
    pub now: String,
    pub strips: Vec<ShownLightStrip>,
    pub scenes: Vec<ShownLightScene>,
    pub stages: Vec<ShownLightStage>,
    pub goes_out: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightStrip {
    pub id: String,
    pub name: String,
    pub about: String,
    pub picture_words: Option<String>,
    pub cells: Vec<String>,
    pub is_used: bool,
    pub says: String,
    pub troubles: Vec<String>,
    pub turn: ShownButton,
    pub follow: Option<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightScene {
    pub name: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightStage {
    pub title: String,
    pub shows: String,
}

impl ShownLights {
    pub(crate) fn of(view: &View) -> Self {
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
                (
                    lights.now,
                    lights
                        .strips
                        .into_iter()
                        .map(|strip| ShownLightStrip {
                            id: strip.strip.clone(),
                            name: strip.name,
                            about: strip.about,
                            picture_words: strip
                                .picture
                                .as_ref()
                                .map(|picture| picture.in_words.clone()),
                            cells: strip.picture.map_or_else(Vec::new, |picture| {
                                picture
                                    .laid_out(296.0)
                                    .cells
                                    .into_iter()
                                    .map(|cell| {
                                        format!(
                                            "#{:02x}{:02x}{:02x}",
                                            cell.colour[0], cell.colour[1], cell.colour[2]
                                        )
                                    })
                                    .collect()
                            }),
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
                        })
                        .collect(),
                    lights
                        .scenes
                        .into_iter()
                        .map(|scene| ShownLightScene {
                            name: scene.name,
                            about: scene.about,
                        })
                        .collect(),
                    lights
                        .stages
                        .into_iter()
                        .map(|stage| ShownLightStage {
                            title: stage.title.to_owned(),
                            shows: stage.shows,
                        })
                        .collect(),
                    lights.goes_out,
                )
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
        }
    }
}
