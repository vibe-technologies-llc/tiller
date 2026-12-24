use std::sync::Arc;

use tiller_client::{
    Action, CameraDeed, CameraSetup, Preset, Session, SettingsDeed, TimelapseChoices, TimelapseDeed,
};

use super::{carried::CarriedDeed, files::file_path};
use crate::MobileError;

const CAMERA_NAME: &str = "name";

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterTimelapseDeed {
    Turn { setting: String, is_on: bool },
    SetNumber { setting: String, value: f64 },
    Choose { setting: String, option: u32 },
    Render,
    SavePictures,
    DeleteFilm { film: String },
    AsShown { deed: Arc<CarriedDeed> },
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterCameraDeed {
    Switch { uid: String, is_on: bool },
    Keep,
    TakeBack,
    Remove { uid: String, name: String },
    Turn { setting: String, is_on: bool },
    SetNumber { setting: String, value: f64 },
    Choose { setting: String, option: u32 },
    Name { name: String },
    AsShown { deed: Arc<CarriedDeed> },
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterSettingsDeed {
    ThemeForAll { id: String, name: String },
    DeleteTheme { id: String, name: String },
    DeletePreset { id: String, name: String },
    AsShown { deed: Arc<CarriedDeed> },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PrinterTarget {
    pub object: String,
    pub celsius: f64,
}

pub(super) fn heat(name: &str, targets: &[PrinterTarget]) -> Action {
    Action::Heat(Preset {
        name: name.to_owned(),
        targets: targets
            .iter()
            .map(|target| (target.object.clone(), target.celsius))
            .collect(),
    })
}

impl PrinterTimelapseDeed {
    pub(super) fn action(&self, session: &Session) -> Result<Action, MobileError> {
        let action = |deed| Ok(Action::Timelapse(deed));
        let setting = |name: &str| {
            let choices = TimelapseChoices::of(session);
            let found = choices.and_then(|choices| {
                let folded = choices.folds.into_iter().flat_map(|fold| fold.settings);

                std::iter::once(choices.switch)
                    .chain(choices.first)
                    .chain(folded)
                    .find(|shown| shown.setting == name)
            });

            found.ok_or_else(|| MobileError::UnknownSetting {
                setting: name.to_owned(),
            })
        };

        match self {
            Self::Turn {
                setting: name,
                is_on,
            } => Ok(setting(name)?.turned(*is_on)),

            Self::SetNumber {
                setting: name,
                value,
            } => Ok(setting(name)?.at(*value)),

            Self::Choose {
                setting: name,
                option,
            } => {
                let option = usize::try_from(*option).unwrap_or(usize::MAX);

                setting(name)?
                    .choosing(option)
                    .ok_or(MobileError::NoSuchChoice {
                        setting: name.clone(),
                    })
            }

            Self::Render => action(TimelapseDeed::Render),
            Self::SavePictures => action(TimelapseDeed::SavePictures),

            Self::DeleteFilm { film } => action(TimelapseDeed::Delete {
                film: file_path(film)?,
            }),

            Self::AsShown { deed } => Ok(deed.action()),
        }
    }
}

impl From<TimelapseDeed> for PrinterTimelapseDeed {
    fn from(deed: TimelapseDeed) -> Self {
        match deed {
            TimelapseDeed::Set(_) => Self::AsShown {
                deed: CarriedDeed::holding(Action::Timelapse(deed)),
            },

            TimelapseDeed::Render => Self::Render,
            TimelapseDeed::SavePictures => Self::SavePictures,

            TimelapseDeed::Delete { film } => Self::DeleteFilm {
                film: film.to_string(),
            },
        }
    }
}

impl PrinterCameraDeed {
    pub(super) fn action(&self, session: &Session) -> Result<Action, MobileError> {
        let setting = |name: &str| {
            let found = CameraSetup::of(session).and_then(|setup| {
                let folded = setup.folds.into_iter().flat_map(|fold| fold.settings);

                setup
                    .first
                    .into_iter()
                    .chain(folded)
                    .find(|shown| shown.key == name)
            });

            found.ok_or_else(|| MobileError::UnknownCameraSetting {
                setting: name.to_owned(),
            })
        };

        Ok(Action::Camera(match self {
            Self::Turn {
                setting: name,
                is_on,
            } => {
                return setting(name)?.turned(*is_on).ok_or_else(|| {
                    MobileError::UnknownCameraSetting {
                        setting: name.clone(),
                    }
                });
            }

            Self::SetNumber {
                setting: name,
                value,
            } => {
                return setting(name)?.at(*value).ok_or_else(|| {
                    MobileError::UnknownCameraSetting {
                        setting: name.clone(),
                    }
                });
            }

            Self::Choose {
                setting: name,
                option,
            } => {
                let option = usize::try_from(*option).unwrap_or(usize::MAX);

                return setting(name)?.choosing(option).ok_or_else(|| {
                    MobileError::NoSuchCameraChoice {
                        setting: name.clone(),
                    }
                });
            }

            Self::Name { name } => {
                return setting(CAMERA_NAME)?
                    .typed(name)
                    .map_err(|words| MobileError::UnfitCameraName { words });
            }

            Self::Switch { uid, is_on } => CameraDeed::Switch {
                uid: uid.clone(),
                is_on: *is_on,
            },
            Self::Keep => CameraDeed::Keep,
            Self::TakeBack => CameraDeed::TakeBack,
            Self::Remove { uid, name } => CameraDeed::Remove {
                uid: uid.clone(),
                name: name.clone(),
            },
            Self::AsShown { deed } => return Ok(deed.action()),
        }))
    }
}

impl From<CameraDeed> for PrinterCameraDeed {
    fn from(deed: CameraDeed) -> Self {
        match deed {
            CameraDeed::Switch { uid, is_on } => Self::Switch { uid, is_on },
            CameraDeed::Keep => Self::Keep,
            CameraDeed::TakeBack => Self::TakeBack,
            CameraDeed::Remove { uid, name } => Self::Remove { uid, name },

            CameraDeed::PutOn { .. } | CameraDeed::Change(_) => Self::AsShown {
                deed: CarriedDeed::holding(Action::Camera(deed)),
            },
        }
    }
}

impl PrinterSettingsDeed {
    pub(super) fn action(&self) -> Action {
        Action::Settings(match self {
            Self::ThemeForAll { id, name } => SettingsDeed::ThemeForAll {
                id: id.clone(),
                name: name.clone(),
            },
            Self::DeleteTheme { id, name } => SettingsDeed::DeleteTheme {
                id: id.clone(),
                name: name.clone(),
            },
            Self::DeletePreset { id, name } => SettingsDeed::DeletePreset {
                id: id.clone(),
                name: name.clone(),
            },
            Self::AsShown { deed } => return deed.action(),
        })
    }
}

impl From<SettingsDeed> for PrinterSettingsDeed {
    fn from(deed: SettingsDeed) -> Self {
        match deed {
            SettingsDeed::ThemeForAll { id, name } => Self::ThemeForAll { id, name },
            SettingsDeed::DeleteTheme { id, name } => Self::DeleteTheme { id, name },
            SettingsDeed::DeletePreset { id, name } => Self::DeletePreset { id, name },

            SettingsDeed::KeepTheme { .. }
            | SettingsDeed::KeepPreset { .. }
            | SettingsDeed::TakeOver(_)
            | SettingsDeed::Measure(_)
            | SettingsDeed::Arrange(_)
            | SettingsDeed::SwitchCheck { .. }
            | SettingsDeed::KeepTest(_)
            | SettingsDeed::DeleteTest(_) => Self::AsShown {
                deed: CarriedDeed::holding(Action::Settings(deed)),
            },
        }
    }
}
