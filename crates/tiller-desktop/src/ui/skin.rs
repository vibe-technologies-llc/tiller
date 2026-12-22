use gpui::{Rgba, rgb};
use tiller_theme::{Colour, Theme};

#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub ground: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub hover: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
}

impl From<&Theme> for Skin {
    fn from(theme: &Theme) -> Self {
        let paint = |colour: Colour| rgb(colour.packed());
        let palette = &theme.palette;

        Self {
            ground: paint(palette.ground),
            panel: paint(palette.panel),
            raised: paint(palette.raised),
            hover: paint(palette.hover),
            border: paint(palette.border),
            text: paint(palette.text),
            muted: paint(palette.muted),
            accent: paint(palette.accent),
        }
    }
}
