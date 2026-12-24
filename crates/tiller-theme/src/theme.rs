use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{Colour, ThemeError};

pub const LINES: usize = 6;
pub const HEIGHTS: usize = 17;

const HIGHEST: usize = HEIGHTS - 1;
const LEVEL: usize = HIGHEST / 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "WrittenPalette")]
pub struct Palette {
    pub ground: Colour,
    pub panel: Colour,
    pub raised: Colour,
    pub hover: Colour,
    pub border: Colour,
    pub text: Colour,
    pub muted: Colour,
    pub accent: Colour,
    pub accent_ink: Colour,
    pub good: Colour,
    pub warning: Colour,
    pub danger: Colour,
    pub heat: Colour,
    pub cool: Colour,
    pub low: Colour,
    pub level: Colour,
    pub high: Colour,
    pub lines: [Colour; LINES],
}

#[derive(Deserialize)]
struct WrittenPalette {
    ground: Colour,
    panel: Colour,
    raised: Colour,
    hover: Colour,
    border: Colour,
    text: Colour,
    muted: Colour,
    accent: Colour,
    accent_ink: Colour,
    good: Colour,
    warning: Colour,
    danger: Colour,
    heat: Colour,
    cool: Colour,
    low: Option<Colour>,
    level: Option<Colour>,
    high: Option<Colour>,
    lines: Option<[Colour; LINES]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Theme {
    pub name: String,
    pub scheme: Scheme,
    pub palette: Palette,
}

impl Theme {
    pub const LARGEST_FILE: usize = 16 * 1024;

    pub fn from_toml(text: &str) -> Result<Self, ThemeError> {
        if text.len() > Self::LARGEST_FILE {
            return Err(ThemeError::TooLarge {
                found: text.len(),
                most: Self::LARGEST_FILE,
            });
        }

        Ok(toml::from_str(text)?)
    }

    pub fn to_toml(&self) -> Result<String, ThemeError> {
        Ok(toml::to_string(self)?)
    }

    pub fn css_variables(&self) -> String {
        let scheme = match self.scheme {
            Scheme::Dark => "dark",
            Scheme::Light => "light",
        };
        let mut css = format!("color-scheme:{scheme};");

        for (name, colour) in self.palette.tokens() {
            let _ = write!(css, "--{name}:{colour};");
        }

        for (index, colour) in self.palette.lines.into_iter().enumerate() {
            let _ = write!(css, "--line-{index}:{colour};");
        }

        for (index, colour) in self.palette.heights().into_iter().enumerate() {
            let _ = write!(css, "--height-{index}:{colour};");
        }

        let _ = write!(css, "--height-ink:{};", self.palette.height_ink());

        css
    }
}

impl From<WrittenPalette> for Palette {
    fn from(written: WrittenPalette) -> Self {
        let WrittenPalette {
            heat,
            cool,
            warning,
            danger,
            good,
            muted,
            ..
        } = written;

        Self {
            ground: written.ground,
            panel: written.panel,
            raised: written.raised,
            hover: written.hover,
            border: written.border,
            text: written.text,
            muted,
            accent: written.accent,
            accent_ink: written.accent_ink,
            good,
            warning,
            danger,
            heat,
            cool,
            low: written.low.unwrap_or(cool),
            level: written.level.unwrap_or(muted),
            high: written.high.unwrap_or(heat),
            lines: written
                .lines
                .unwrap_or([heat, cool, warning, danger, good, muted]),
        }
    }
}

impl Palette {
    #[allow(clippy::cast_precision_loss)]
    pub fn heights(&self) -> [Colour; HEIGHTS] {
        std::array::from_fn(|index| {
            let share = index.abs_diff(LEVEL) as f64 / LEVEL as f64;
            let end = if index < LEVEL { self.low } else { self.high };

            self.level.towards(end, share)
        })
    }

    pub fn height_ink(&self) -> Colour {
        let at_worst = |ink: Colour| {
            self.heights()
                .into_iter()
                .map(|height| ink.contrast(height))
                .fold(f64::INFINITY, f64::min)
        };

        if at_worst(self.text) > at_worst(self.ground) {
            self.text
        } else {
            self.ground
        }
    }

    pub fn tokens(&self) -> [(&'static str, Colour); 17] {
        [
            ("ground", self.ground),
            ("panel", self.panel),
            ("raised", self.raised),
            ("hover", self.hover),
            ("border", self.border),
            ("text", self.text),
            ("muted", self.muted),
            ("accent", self.accent),
            ("accent-ink", self.accent_ink),
            ("good", self.good),
            ("warning", self.warning),
            ("danger", self.danger),
            ("heat", self.heat),
            ("cool", self.cool),
            ("low", self.low),
            ("level", self.level),
            ("high", self.high),
        ]
    }
}
