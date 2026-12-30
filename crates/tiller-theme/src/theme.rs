use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::{Colour, ThemeError};

pub const LINES: usize = 6;
pub const HEIGHTS: usize = 17;

const HIGHEST: usize = HEIGHTS - 1;
const LEVEL: usize = HIGHEST / 2;
const PRESSED: f64 = 0.1;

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
    pub movement: Colour,
    pub extrusion: Colour,
    pub macros: Colour,
    pub numbers: Colour,
    pub texts: Colour,
    pub marks: Colour,
    pub templates: Colour,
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
    movement: Option<Colour>,
    extrusion: Option<Colour>,
    macros: Option<Colour>,
    numbers: Option<Colour>,
    texts: Option<Colour>,
    marks: Option<Colour>,
    templates: Option<Colour>,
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
    const SHADOW: &str = "0 10px 15px -3px #0000001a,0 4px 6px -4px #0000001a";

    pub fn from_toml(text: &str) -> Result<Self, ThemeError> {
        Self::refuse_if_too_large(text)?;

        Ok(toml::from_str(text)?)
    }

    pub fn to_toml(&self) -> Result<String, ThemeError> {
        let written = toml::to_string(self)?;

        Self::refuse_if_too_large(&written)?;

        Ok(written)
    }

    fn refuse_if_too_large(file: &str) -> Result<(), ThemeError> {
        if file.len() > Self::LARGEST_FILE {
            return Err(ThemeError::TooLarge {
                found: file.len(),
                most: Self::LARGEST_FILE,
            });
        }

        Ok(())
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
        let _ = write!(css, "--lifted:{};", self.palette.lifted());
        let _ = write!(css, "--pressed:{};", self.palette.pressed());
        let _ = write!(css, "--accent-pressed:{};", self.palette.accent_pressed());
        let _ = write!(css, "--shadow:{};", Self::SHADOW);

        css
    }
}

impl From<WrittenPalette> for Palette {
    fn from(written: WrittenPalette) -> Self {
        let WrittenPalette {
            text,
            accent,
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
            text,
            muted,
            accent,
            accent_ink: written.accent_ink,
            good,
            warning,
            danger,
            heat,
            cool,
            low: written.low.unwrap_or(cool),
            level: written.level.unwrap_or(muted),
            high: written.high.unwrap_or(heat),
            movement: written.movement.unwrap_or(good),
            extrusion: written.extrusion.unwrap_or(half_way(heat, danger)),
            macros: written
                .macros
                .unwrap_or(half_way(accent, danger).towards(text, 0.25)),
            numbers: written.numbers.unwrap_or(half_way(text, warning)),
            texts: written.texts.unwrap_or(half_way(text, good)),
            marks: written.marks.unwrap_or(half_way(cool, good)),
            templates: written.templates.unwrap_or(warning),
            lines: written
                .lines
                .unwrap_or([heat, cool, warning, danger, good, muted]),
        }
    }
}

fn half_way(one: Colour, other: Colour) -> Colour {
    one.towards(other, 0.5)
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

    #[must_use]
    pub fn lifted(&self) -> Colour {
        let lightness = |colour: Colour| {
            colour
                .packed()
                .to_be_bytes()
                .map(u16::from)
                .iter()
                .sum::<u16>()
        };

        if lightness(self.panel) > lightness(self.hover) {
            self.panel
        } else {
            self.hover
        }
    }

    #[must_use]
    pub fn pressed(&self) -> Colour {
        self.hover.towards(self.text, PRESSED)
    }

    #[must_use]
    pub fn accent_pressed(&self) -> Colour {
        self.accent.towards(self.accent_ink, PRESSED)
    }

    #[must_use]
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

    pub fn tokens(&self) -> [(&'static str, Colour); 24] {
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
            ("movement", self.movement),
            ("extrusion", self.extrusion),
            ("macros", self.macros),
            ("numbers", self.numbers),
            ("texts", self.texts),
            ("marks", self.marks),
            ("templates", self.templates),
        ]
    }
}
