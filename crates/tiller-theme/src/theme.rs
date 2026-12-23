use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{Colour, ThemeError};

pub const LINES: usize = 6;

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
    lines: Option<[Colour; LINES]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Theme {
    pub name: String,
    pub scheme: Scheme,
    pub palette: Palette,
}

impl Theme {
    pub fn from_toml(text: &str) -> Result<Self, ThemeError> {
        Ok(toml::from_str(text)?)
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
            lines: written
                .lines
                .unwrap_or([heat, cool, warning, danger, good, muted]),
        }
    }
}

impl Palette {
    pub fn tokens(&self) -> [(&'static str, Colour); 14] {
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
        ]
    }
}
