use std::{
    fmt::{self, Display, Formatter},
    str::FromStr,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{0:?} is not a colour such as #ff8800 or, with white, #ff880040")]
pub struct ColourError(pub String);

#[derive(
    Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize,
)]
#[serde(try_from = "String", into = "String")]
pub struct Rgbw {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub white: u8,
}

impl Rgbw {
    pub const DARK: Self = Self::rgb(0, 0, 0);

    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            red,
            green,
            blue,
            white: 0,
        }
    }

    pub fn of_levels(levels: [f64; 4]) -> Self {
        Self::from(levels.map(|level| byte(level * 255.0)))
    }

    pub fn channels(self) -> [u8; 4] {
        [self.red, self.green, self.blue, self.white]
    }

    pub fn levels(self) -> [f64; 4] {
        self.channels().map(|channel| f64::from(channel) / 255.0)
    }

    pub fn is_dark(self) -> bool {
        self == Self::DARK
    }

    #[must_use]
    pub fn dimmed_to(self, level: f64) -> Self {
        Self::DARK.towards(self, level)
    }

    #[must_use]
    pub fn towards(self, other: Self, share: f64) -> Self {
        let share = if share.is_nan() {
            0.0
        } else {
            share.clamp(0.0, 1.0)
        };
        let (from, to) = (self.channels(), other.channels());

        Self::from([0, 1, 2, 3].map(|channel: usize| {
            let (from, to) = (f64::from(from[channel]), f64::from(to[channel]));

            byte(from + (to - from) * share)
        }))
    }

    #[must_use]
    pub fn on_a_strip_without_white(self) -> Self {
        Self::rgb(
            self.red.saturating_add(self.white),
            self.green.saturating_add(self.white),
            self.blue.saturating_add(self.white),
        )
    }

    #[must_use]
    pub fn of_hue(turn: f64) -> Self {
        let sixth = turn.rem_euclid(1.0) * 6.0;

        let channel = |offset: f64| {
            let away = ((sixth + offset).rem_euclid(6.0) - 3.0).abs();

            byte((away - 1.0).clamp(0.0, 1.0) * 255.0)
        };

        Self::rgb(channel(0.0), channel(4.0), channel(2.0))
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

impl From<[u8; 4]> for Rgbw {
    fn from([red, green, blue, white]: [u8; 4]) -> Self {
        Self {
            red,
            green,
            blue,
            white,
        }
    }
}

impl Display for Rgbw {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            red,
            green,
            blue,
            white,
        } = self;

        write!(formatter, "#{red:02x}{green:02x}{blue:02x}")?;

        if *white > 0 {
            write!(formatter, "{white:02x}")?;
        }

        Ok(())
    }
}

impl FromStr for Rgbw {
    type Err = ColourError;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        let refused = || ColourError(written.to_owned());

        let digits = written.strip_prefix('#').ok_or_else(refused)?;
        let is_whole =
            matches!(digits.len(), 6 | 8) && digits.bytes().all(|digit| digit.is_ascii_hexdigit());

        if !is_whole {
            return Err(refused());
        }

        let mut channels = [0; 4];

        for (channel, start) in channels.iter_mut().zip((0..digits.len()).step_by(2)) {
            *channel = u8::from_str_radix(&digits[start..start + 2], 16).map_err(|_| refused())?;
        }

        Ok(Self::from(channels))
    }
}

impl TryFrom<String> for Rgbw {
    type Error = ColourError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        written.parse()
    }
}

impl From<Rgbw> for String {
    fn from(colour: Rgbw) -> Self {
        colour.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_written_as_it_is_read_and_white_only_where_there_is_some() {
        for written in ["#ff8800", "#00000010", "#000000"] {
            assert_eq!(written.parse::<Rgbw>().unwrap().to_string(), written);
        }

        assert_eq!("#FF880000".parse::<Rgbw>().unwrap().to_string(), "#ff8800");
    }

    #[test]
    fn what_is_no_colour_is_refused() {
        for written in [
            "", "#", "ff8800", "#ff88", "#ff88000", "#ff880g", "#+f8800", "#äöü",
        ] {
            assert_eq!(
                written.parse::<Rgbw>(),
                Err(ColourError(written.to_owned())),
                "{written:?}"
            );
        }
    }

    #[test]
    fn a_colour_survives_klippers_numbers() {
        for channel in 0..=255 {
            let colour = Rgbw::from([channel, 255 - channel, channel, channel]);
            let sent = colour
                .levels()
                .map(|level| format!("{level:.4}").parse::<f64>().unwrap());

            assert_eq!(Rgbw::of_levels(sent), colour);
        }
    }

    #[test]
    fn white_is_mixed_out_of_the_others_where_a_strip_has_none() {
        let warm = Rgbw::from([60, 20, 0, 200]);

        assert_eq!(warm.on_a_strip_without_white(), Rgbw::rgb(255, 220, 200));
    }

    #[test]
    fn hues_go_round_from_red_over_green_and_blue() {
        assert_eq!(Rgbw::of_hue(0.0), Rgbw::rgb(255, 0, 0));
        assert_eq!(Rgbw::of_hue(1.0 / 3.0), Rgbw::rgb(0, 255, 0));
        assert_eq!(Rgbw::of_hue(2.0 / 3.0), Rgbw::rgb(0, 0, 255));
        assert_eq!(Rgbw::of_hue(1.0), Rgbw::rgb(255, 0, 0));
    }
}
