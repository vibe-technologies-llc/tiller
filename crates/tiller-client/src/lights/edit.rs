use tiller_protocol::lights::{Rgbw, Stage};

use super::words::{colour_name, on_screen};
use crate::{Channel, Scale, Tint};

pub(super) const NOT_WRITTEN_AS_A_COLOUR: &str = "Written as #rrggbb, such as #ff8800";
const NOT_WRITTEN_WITH_WHITE: &str =
    "Written as #rrggbb, or #rrggbbww with white, such as #ff880040";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LightsSubject {
    Strip(String),
    Stages,
    Scene(Option<String>),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum LightsKey {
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

#[derive(Clone, Debug, PartialEq)]
pub enum LightsEdit {
    Stage(Stage),
    Progress(f64),
    Pick(usize),
    Add,
    Remove,
    Turn(LightsKey, bool),
    Put(LightsKey, f64),
    Choose(LightsKey, usize),
    Write(LightsKey, String),
    Paint(LightsKey, Rgbw),
}

#[derive(Clone, Debug, PartialEq)]
pub enum LightsKnob {
    Text {
        text: String,
        problem: Option<String>,
    },
    Switch(bool),
    Number {
        value: f64,
        scale: Scale,
        unit: &'static str,
    },
    Slider {
        value: f64,
        scale: Scale,
        unit: &'static str,
    },
    Choice {
        options: Vec<String>,
        chosen: usize,
    },
    Colour(ColourKnob),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColourKnob {
    pub colour: Rgbw,
    pub has_white: bool,
    pub typed: TypedColour,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedColour {
    pub text: String,
    pub problem: Option<&'static str>,
}

impl LightsKey {
    pub const ALL: [Self; 14] = [
        Self::Brightness,
        Self::Reversed,
        Self::PartName,
        Self::PartFirst,
        Self::PartLast,
        Self::PartBrightness,
        Self::PartReversed,
        Self::PartShows,
        Self::InTheScene,
        Self::Shows,
        Self::Colour,
        Self::Background,
        Self::SceneName,
        Self::GoesOutAfter,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Brightness => "brightness",
            Self::Reversed => "reversed",
            Self::PartName => "part-name",
            Self::PartFirst => "part-first",
            Self::PartLast => "part-last",
            Self::PartBrightness => "part-brightness",
            Self::PartReversed => "part-reversed",
            Self::PartShows => "part-shows",
            Self::InTheScene => "in-the-scene",
            Self::Shows => "shows",
            Self::Colour => "colour",
            Self::Background => "background",
            Self::SceneName => "scene-name",
            Self::GoesOutAfter => "goes-out-after",
        }
    }
}

impl ColourKnob {
    pub const HEXADECIMAL: &str = "As a number";
    pub const SCALE: Scale = Scale {
        lowest: 0.0,
        highest: 255.0,
        step: 1.0,
        decimals: 0,
    };

    pub fn new(colour: Rgbw, has_white: bool, typed: Option<&str>) -> Self {
        let typed = match typed {
            Some(text) => TypedColour {
                text: text.to_owned(),
                problem: TypedColour::read(text, has_white).err(),
            },

            None => TypedColour {
                text: colour.to_string(),
                problem: None,
            },
        };

        Self {
            colour,
            has_white,
            typed,
        }
    }

    pub fn channels(&self) -> &'static [Channel] {
        if self.has_white {
            &Channel::ALL
        } else {
            &Channel::ALL[..3]
        }
    }

    pub fn level_of(&self, channel: Channel) -> f64 {
        f64::from(self.colour.channels()[channel.index()])
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn with(&self, channel: Channel, level: f64) -> Rgbw {
        let mut channels = self.colour.channels();

        channels[channel.index()] = level.round().clamp(0.0, 255.0) as u8;
        channels.into()
    }

    pub fn tinted(&self, tint: Tint) -> Rgbw {
        tint.on_a_strip(self.has_white)
    }

    pub fn in_words(&self) -> String {
        colour_name(self.colour)
    }

    pub fn glow(&self) -> Option<[u8; 3]> {
        (!self.colour.is_dark()).then(|| on_screen(self.colour))
    }
}

impl TypedColour {
    pub fn read(text: &str, has_white: bool) -> Result<Rgbw, &'static str> {
        let trimmed = text.trim();
        let written = if trimmed.starts_with('#') {
            trimmed.to_owned()
        } else {
            format!("#{trimmed}")
        };

        let refused = if has_white {
            NOT_WRITTEN_WITH_WHITE
        } else {
            NOT_WRITTEN_AS_A_COLOUR
        };

        written
            .parse::<Rgbw>()
            .ok()
            .filter(|colour| has_white || colour.white == 0)
            .ok_or(refused)
    }
}

impl Tint {
    pub fn on_a_strip(self, has_white: bool) -> Rgbw {
        let color = self.color(has_white);

        Rgbw::of_levels([color.red, color.green, color.blue, color.white])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_typed_with_or_without_its_sign_and_white_only_where_there_is_some() {
        let orange = Rgbw::rgb(255, 136, 0);

        assert_eq!(TypedColour::read("ff8800", false), Ok(orange));
        assert_eq!(TypedColour::read(" #FF8800 ", false), Ok(orange));
        assert_eq!(
            TypedColour::read("#ff880040", false),
            Err(NOT_WRITTEN_AS_A_COLOUR)
        );
        assert_eq!(
            TypedColour::read("#ff880040", true),
            Ok(Rgbw {
                white: 0x40,
                ..orange
            })
        );
        assert_eq!(
            TypedColour::read("orange", true),
            Err(NOT_WRITTEN_WITH_WHITE)
        );
    }

    #[test]
    fn white_is_its_own_channel_only_on_a_strip_that_has_one() {
        let on_rgb = ColourKnob::new(Rgbw::DARK, false, None);
        let on_rgbw = ColourKnob::new(Rgbw::DARK, true, None);

        assert_eq!(on_rgb.channels().len(), 3);
        assert_eq!(on_rgb.tinted(Tint::White).to_string(), "#ffffff");
        assert_eq!(on_rgbw.channels().len(), 4);
        assert_eq!(on_rgbw.tinted(Tint::White).to_string(), "#000000ff");
        assert_eq!(on_rgbw.with(Channel::White, 128.0).white, 128);
    }
}
