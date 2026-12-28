use tiller_client::{LightsDesk, LightsEdit, LightsKey, LightsKnob, LightsSubject, Session, Tint};
use tiller_protocol::lights::Rgbw;

use crate::ShownChannel;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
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

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterTint {
    White,
    Warm,
    Red,
    Orange,
    Green,
    Cyan,
    Blue,
    Purple,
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
    Tinted {
        key: PrinterLightsKey,
        tint: PrinterTint,
    },
    Level {
        key: PrinterLightsKey,
        channel: ShownChannel,
        level: f64,
    },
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

impl From<LightsSubject> for PrinterLightsSubject {
    fn from(subject: LightsSubject) -> Self {
        match subject {
            LightsSubject::Strip(id) => Self::Strip { id },
            LightsSubject::Stages => Self::Stages,
            LightsSubject::Scene(name) => Self::Scene { name },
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

impl From<LightsKey> for PrinterLightsKey {
    fn from(key: LightsKey) -> Self {
        match key {
            LightsKey::Brightness => Self::Brightness,
            LightsKey::Reversed => Self::Reversed,
            LightsKey::PartName => Self::PartName,
            LightsKey::PartFirst => Self::PartFirst,
            LightsKey::PartLast => Self::PartLast,
            LightsKey::PartBrightness => Self::PartBrightness,
            LightsKey::PartReversed => Self::PartReversed,
            LightsKey::PartShows => Self::PartShows,
            LightsKey::InTheScene => Self::InTheScene,
            LightsKey::Shows => Self::Shows,
            LightsKey::Colour => Self::Colour,
            LightsKey::Background => Self::Background,
            LightsKey::SceneName => Self::SceneName,
            LightsKey::GoesOutAfter => Self::GoesOutAfter,
        }
    }
}

impl From<PrinterTint> for Tint {
    fn from(tint: PrinterTint) -> Self {
        match tint {
            PrinterTint::White => Self::White,
            PrinterTint::Warm => Self::Warm,
            PrinterTint::Red => Self::Red,
            PrinterTint::Orange => Self::Orange,
            PrinterTint::Green => Self::Green,
            PrinterTint::Cyan => Self::Cyan,
            PrinterTint::Blue => Self::Blue,
            PrinterTint::Purple => Self::Purple,
        }
    }
}

impl From<Tint> for PrinterTint {
    fn from(tint: Tint) -> Self {
        match tint {
            Tint::White => Self::White,
            Tint::Warm => Self::Warm,
            Tint::Red => Self::Red,
            Tint::Orange => Self::Orange,
            Tint::Green => Self::Green,
            Tint::Cyan => Self::Cyan,
            Tint::Blue => Self::Blue,
            Tint::Purple => Self::Purple,
        }
    }
}

impl PrinterLightsEdit {
    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Self::Progress { percent: number }
            | Self::Put { value: number, .. }
            | Self::Level { level: number, .. } => number.is_finite(),

            Self::Stage { .. }
            | Self::Pick { .. }
            | Self::Add
            | Self::Remove
            | Self::Turn { .. }
            | Self::Choose { .. }
            | Self::Write { .. }
            | Self::Paint { .. }
            | Self::Tinted { .. } => true,
        }
    }

    pub(crate) fn into_edit(self, session: &Session) -> Option<LightsEdit> {
        Some(match self {
            Self::Stage { stage } => return LightsDesk::stage_at(index(stage)),
            Self::Progress { percent } => LightsEdit::Progress(percent),
            Self::Pick { at } => LightsEdit::Pick(index(at)),
            Self::Add => LightsEdit::Add,
            Self::Remove => LightsEdit::Remove,
            Self::Turn { key, is_on } => LightsEdit::Turn(key.into(), is_on),
            Self::Put { key, value } => LightsEdit::Put(key.into(), value),
            Self::Choose { key, at } => LightsEdit::Choose(key.into(), index(at)),
            Self::Write { key, text } => LightsEdit::Write(key.into(), text),

            Self::Paint {
                key,
                red,
                green,
                blue,
                white,
            } => LightsEdit::Paint(key.into(), Rgbw::from([red, green, blue, white])),

            Self::Tinted { key, tint } => {
                let colour = colour_knob(session, key.into())?.tinted(tint.into());

                LightsEdit::Paint(key.into(), colour)
            }

            Self::Level {
                key,
                channel,
                level,
            } => {
                let colour = colour_knob(session, key.into())?.with(channel.into(), level);

                LightsEdit::Paint(key.into(), colour)
            }
        })
    }
}

fn index(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}

fn colour_knob(session: &Session, key: LightsKey) -> Option<tiller_client::ColourKnob> {
    let desk = LightsDesk::of(session)?;

    desk.first
        .into_iter()
        .chain(desk.groups.into_iter().flat_map(|group| group.settings))
        .find_map(|setting| match setting.knob {
            LightsKnob::Colour(knob) if setting.key == key => Some(knob),
            _ => None,
        })
}
