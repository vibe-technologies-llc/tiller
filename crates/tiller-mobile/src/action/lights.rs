use tiller_client::{Action, LightsDeed, LightsEdit, LightsKey, LightsSubject};
use tiller_protocol::lights::Rgbw;

use super::CarriedDeed;

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterLightsDeed {
    Turn {
        strip: String,
        is_on: bool,
    },
    Show {
        strip: String,
        part: Option<String>,
        red: u8,
        green: u8,
        blue: u8,
        white: u8,
    },
    FollowThePrint {
        strip: String,
        part: Option<String>,
    },
    Apply {
        scene: String,
    },
    DeleteScene {
        scene: String,
    },
    Forget {
        strip: String,
    },
    Preview,
    EndPreview,
    Keep,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterLightsSubject {
    Strip { id: String },
    Stages,
    Scene { name: Option<String> },
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterLightsKey {
    Brightness,
    Reversed,
    PartName,
    PartFirst,
    PartLast,
    PartBrightness,
    PartReversed,
    PartShows,
    InTheScene,
    Shows,
    Colour,
    Background,
    SceneName,
    GoesOutAfter,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterLightsEdit {
    Stage {
        stage: u32,
    },
    Progress {
        percent: f64,
    },
    Pick {
        at: u32,
    },
    Add,
    Remove,
    Turn {
        key: PrinterLightsKey,
        is_on: bool,
    },
    Put {
        key: PrinterLightsKey,
        value: f64,
    },
    Choose {
        key: PrinterLightsKey,
        at: u32,
    },
    Write {
        key: PrinterLightsKey,
        text: String,
    },
    Paint {
        key: PrinterLightsKey,
        red: u8,
        green: u8,
        blue: u8,
        white: u8,
    },
}

impl From<PrinterLightsDeed> for LightsDeed {
    fn from(deed: PrinterLightsDeed) -> Self {
        match deed {
            PrinterLightsDeed::Turn { strip, is_on } => Self::Turn { strip, is_on },
            PrinterLightsDeed::Show {
                strip,
                part,
                red,
                green,
                blue,
                white,
            } => Self::Show {
                strip,
                part,
                look: tiller_protocol::lights::Look::in_one_colour(
                    tiller_protocol::lights::Shows::Still,
                    Rgbw::from([red, green, blue, white]),
                ),
            },

            PrinterLightsDeed::FollowThePrint { strip, part } => {
                Self::FollowThePrint { strip, part }
            }

            PrinterLightsDeed::Apply { scene } => Self::Apply { scene },
            PrinterLightsDeed::DeleteScene { scene } => Self::DeleteScene { scene },
            PrinterLightsDeed::Forget { strip } => Self::Forget { strip },
            PrinterLightsDeed::Preview => Self::Preview,
            PrinterLightsDeed::EndPreview => Self::EndPreview,
            PrinterLightsDeed::Keep => Self::Keep,
        }
    }
}

impl From<PrinterLightsSubject> for LightsSubject {
    fn from(subject: PrinterLightsSubject) -> Self {
        match subject {
            PrinterLightsSubject::Strip { id } => Self::Strip(id),
            PrinterLightsSubject::Stages => Self::Stages,
            PrinterLightsSubject::Scene { name } => Self::Scene(name),
        }
    }
}

impl From<PrinterLightsKey> for LightsKey {
    fn from(key: PrinterLightsKey) -> Self {
        match key {
            PrinterLightsKey::Brightness => Self::Brightness,
            PrinterLightsKey::Reversed => Self::Reversed,
            PrinterLightsKey::PartName => Self::PartName,
            PrinterLightsKey::PartFirst => Self::PartFirst,
            PrinterLightsKey::PartLast => Self::PartLast,
            PrinterLightsKey::PartBrightness => Self::PartBrightness,
            PrinterLightsKey::PartReversed => Self::PartReversed,
            PrinterLightsKey::PartShows => Self::PartShows,
            PrinterLightsKey::InTheScene => Self::InTheScene,
            PrinterLightsKey::Shows => Self::Shows,
            PrinterLightsKey::Colour => Self::Colour,
            PrinterLightsKey::Background => Self::Background,
            PrinterLightsKey::SceneName => Self::SceneName,
            PrinterLightsKey::GoesOutAfter => Self::GoesOutAfter,
        }
    }
}

impl PrinterLightsEdit {
    pub(crate) fn into_edit(self) -> Result<LightsEdit, crate::MobileError> {
        let edit = match self {
            Self::Stage { stage } => {
                tiller_client::LightsDesk::stage_at(usize::try_from(stage).unwrap_or(usize::MAX))
            }

            Self::Progress { percent } => Some(LightsEdit::Progress(percent)),
            Self::Pick { at } => Some(LightsEdit::Pick(usize::try_from(at).unwrap_or(usize::MAX))),
            Self::Add => Some(LightsEdit::Add),
            Self::Remove => Some(LightsEdit::Remove),
            Self::Turn { key, is_on } => Some(LightsEdit::Turn(key.into(), is_on)),
            Self::Put { key, value } => Some(LightsEdit::Put(key.into(), value)),
            Self::Choose { key, at } => Some(LightsEdit::Choose(
                key.into(),
                usize::try_from(at).unwrap_or(usize::MAX),
            )),
            Self::Write { key, text } => Some(LightsEdit::Write(key.into(), text)),
            Self::Paint {
                key,
                red,
                green,
                blue,
                white,
            } => Some(LightsEdit::Paint(
                key.into(),
                Rgbw::from([red, green, blue, white]),
            )),
        };
        edit.ok_or(crate::MobileError::LightsEditUnavailable)
    }
}

impl From<PrinterLightsDeed> for crate::PrinterAction {
    fn from(deed: PrinterLightsDeed) -> Self {
        Self::Lights {
            deed: CarriedDeed::holding(Action::Lights(deed.into())),
        }
    }
}
