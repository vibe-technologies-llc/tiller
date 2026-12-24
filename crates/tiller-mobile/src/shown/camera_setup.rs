use tiller_client::{CameraKnob, CameraOption, CameraSetting, CameraSetup};

use super::common::ShownBlank;
use crate::{ShownButton, ShownScale, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameraSettings {
    pub blank: Option<ShownBlank>,
    pub setup: Option<ShownCameraSetup>,
    pub back_label: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameraSetup {
    pub title: String,
    pub picture_label: String,
    pub settings_label: String,
    pub is_changed: bool,
    pub news: String,
    pub first: Vec<ShownCameraLine>,
    pub folds: Vec<ShownCameraFold>,
    pub keep: ShownButton,
    pub take_back: ShownButton,
    pub switch: ShownButton,
    pub remove: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameraFold {
    pub title: String,
    pub words: Vec<String>,
    pub settings: Vec<ShownCameraLine>,
    pub deed: Option<ShownButton>,
    pub try_encoders_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameraLine {
    pub setting: String,
    pub label: String,
    pub help: Option<String>,
    pub refused: Option<String>,
    pub knob: ShownCameraKnob,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ShownCameraKnob {
    Text { value: String },
    Switch { is_on: bool },
    Number { value: f64, scale: ShownScale },
    Slider { value: f64, scale: ShownScale },
    Choice { options: Vec<ShownCameraOption> },
    Menu { options: Vec<ShownCameraOption> },
    List { options: Vec<ShownCameraOption> },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownCameraOption {
    pub label: String,
    pub note: Option<String>,
    pub refused: Option<String>,
    pub is_chosen: bool,
}

impl ShownCameraSettings {
    pub(crate) fn of(view: &View) -> Option<Self> {
        view.wishes.camera_setup.as_ref()?;

        let setup = CameraSetup::of(view.session).map(|setup| ShownCameraSetup::of(view, setup));
        let blank = setup.is_none().then(|| {
            let blank = CameraSetup::blank(view.session);

            ShownBlank::new(blank.title, blank.words, blank.can_try_again)
        });

        Some(Self {
            blank,
            setup,
            back_label: CameraSetup::BACK.to_owned(),
        })
    }
}

impl ShownCameraSetup {
    fn of(view: &View, setup: CameraSetup) -> Self {
        let folds = setup
            .folds
            .into_iter()
            .map(|fold| {
                let try_encoders_label = fold
                    .can_try_the_encoders_again()
                    .then(|| CameraSetup::TRY_ENCODERS.to_owned());

                ShownCameraFold {
                    title: fold.title.to_owned(),
                    words: fold.words,
                    settings: fold.settings.into_iter().map(Into::into).collect(),
                    deed: fold
                        .deed
                        .map(|(label, action)| view.labelled(label, action)),
                    try_encoders_label,
                }
            })
            .collect();

        Self {
            title: setup.title,
            picture_label: CameraSetup::PICTURE.to_owned(),
            settings_label: CameraSetup::SETTINGS.to_owned(),
            is_changed: setup.is_changed,
            news: setup.news,
            first: setup.first.into_iter().map(Into::into).collect(),
            folds,
            keep: view.button(CameraSetup::keep()),
            take_back: view.button(CameraSetup::take_back()),
            switch: view.button(setup.switch),
            remove: view.button(setup.remove),
        }
    }
}

impl From<CameraSetting> for ShownCameraLine {
    fn from(setting: CameraSetting) -> Self {
        let options = |options: Vec<CameraOption>| {
            options
                .into_iter()
                .map(|option| ShownCameraOption {
                    label: option.label,
                    note: option.note,
                    refused: option.refused,
                    is_chosen: option.is_chosen,
                })
                .collect()
        };
        let knob = match setting.knob {
            CameraKnob::Text(value) => ShownCameraKnob::Text { value },
            CameraKnob::Switch(is_on) => ShownCameraKnob::Switch { is_on },

            CameraKnob::Number { value, scale, unit } => ShownCameraKnob::Number {
                value,
                scale: ShownScale::from_parts(scale, unit),
            },

            CameraKnob::Slider { value, scale, unit } => ShownCameraKnob::Slider {
                value,
                scale: ShownScale::from_parts(scale, unit),
            },

            CameraKnob::Choice(all) => ShownCameraKnob::Choice {
                options: options(all),
            },
            CameraKnob::Menu(all) => ShownCameraKnob::Menu {
                options: options(all),
            },
            CameraKnob::List(all) => ShownCameraKnob::List {
                options: options(all),
            },
        };

        Self {
            setting: setting.key,
            label: setting.label,
            help: setting.help,
            refused: setting.refused,
            knob,
        }
    }
}
