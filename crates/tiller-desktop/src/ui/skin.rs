use gpui::{App, BoxShadow, Global, Pixels, Rgba, Styled, Window, WindowAppearance, px, rgb};
use tiller_client::{CodeInk, ConsoleInk, Tone};
use tiller_theme::{Colour, HEIGHTS, LINES, Theme};

const BACKDROP: f32 = 0.8;
const SELECTION: f32 = 0.35;
const REFUSED: f32 = 0.5;
const SHEET_RADIUS: Pixels = px(16.0);
const LEAST_CONTRAST: f64 = 4.5;
const STRONGEST_WASH: f64 = 0.62;
const WASH_STEP: f64 = 0.04;
const LIFT_IN_THE_DARK: f64 = 0.12;
const LIFT_IN_THE_LIGHT: f64 = 0.45;
const WHITE: Colour = Colour::hex(0x00ff_ffff);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub ground: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub hover: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub accent_ink: Rgba,
    pub good: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub heat: Rgba,
    ground_as_kept: Colour,
    is_dark: bool,
    read_on_a_wash: [Colour; 3],
    lines: [Colour; LINES],
}

impl Global for Skin {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightColours {
    shades: [Colour; HEIGHTS],
    ink: Colour,
}

impl Global for HeightColours {}

impl HeightColours {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    pub fn shade(self, shade: usize) -> Rgba {
        paint(self.shades[shade.min(HEIGHTS - 1)])
    }

    pub fn ink(self) -> Rgba {
        paint(self.ink)
    }
}

impl From<&Theme> for HeightColours {
    fn from(theme: &Theme) -> Self {
        Self {
            shades: theme.palette.heights(),
            ink: theme.palette.height_ink(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeColours([Rgba; CodeInk::ALL.len()]);

impl Global for CodeColours {}

impl CodeColours {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    pub fn ink(self, ink: CodeInk) -> Rgba {
        self.0[ink as usize]
    }
}

impl From<&Theme> for CodeColours {
    fn from(theme: &Theme) -> Self {
        Self(CodeInk::ALL.map(|ink| paint(theme.palette.colour(ink.token()))))
    }
}

impl Skin {
    pub fn of(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    pub fn line(self, colour: usize) -> Rgba {
        self.lines.get(colour).copied().map_or(self.text, paint)
    }

    pub fn tone(self, tone: Tone) -> Rgba {
        match tone {
            Tone::Quiet => self.muted,
            Tone::Good => self.good,
            Tone::Warning => self.warning,
            Tone::Danger => self.danger,
        }
    }

    pub fn ink(self, ink: ConsoleInk) -> Rgba {
        match ink {
            ConsoleInk::Sent => self.accent,
            ConsoleInk::Said => self.text,
            ConsoleInk::Quiet => self.muted,
            ConsoleInk::Good => self.good,
            ConsoleInk::Warning => self.warning,
            ConsoleInk::Danger => self.danger,
        }
    }

    pub fn backdrop(self) -> Rgba {
        Rgba {
            a: BACKDROP,
            ..self.ground
        }
    }

    pub fn selection(self) -> Rgba {
        Rgba {
            a: SELECTION,
            ..self.accent
        }
    }

    pub fn sunken(self) -> Rgba {
        Rgba {
            a: REFUSED,
            ..self.raised
        }
    }

    pub fn lifted(self) -> Rgba {
        let lightness = |colour: Rgba| colour.r + colour.g + colour.b;

        if lightness(self.panel) > lightness(self.hover) {
            self.panel
        } else {
            self.hover
        }
    }

    pub fn wash(self, tint: Colour) -> Rgba {
        paint(self.wash_as_kept(tint))
    }

    fn wash_as_kept(self, tint: Colour) -> Colour {
        let lifted = tint.towards(
            WHITE,
            if self.is_dark {
                LIFT_IN_THE_DARK
            } else {
                LIFT_IN_THE_LIGHT
            },
        );
        let reads_on = |wash: Colour| {
            self.read_on_a_wash
                .into_iter()
                .all(|ink| ink.contrast(wash) >= LEAST_CONTRAST)
        };

        let mut share = STRONGEST_WASH;

        while share > 0.0 {
            let wash = self.ground_as_kept.towards(lifted, share);

            if reads_on(wash) {
                return wash;
            }

            share -= WASH_STEP;
        }

        self.ground_as_kept
    }

    pub fn tinted(colour: Rgba, share: f32) -> Rgba {
        Rgba { a: share, ..colour }
    }

    pub fn clear(self) -> Rgba {
        Rgba {
            a: 0.0,
            ..self.panel
        }
    }

    pub fn ring<S: Styled>(self, focused: S) -> S {
        self.ring_in(self.accent, focused)
    }

    pub fn ring_in<S: Styled>(self, colour: Rgba, focused: S) -> S {
        focused.shadow(vec![
            BoxShadow::new(px(0.0), px(0.0), colour.into()).spread_radius(px(4.0)),
            BoxShadow::new(px(0.0), px(0.0), self.ground.into()).spread_radius(px(2.0)),
        ])
    }
}

pub trait Sheet: Styled + Sized {
    fn sheet(self, skin: Skin) -> Self {
        self.rounded(SHEET_RADIUS)
            .border_1()
            .border_color(skin.panel)
            .bg(skin.panel)
    }
}

impl<S: Styled> Sheet for S {}

pub fn wear(theme: &Theme, cx: &mut App) {
    let (skin, heights) = (Skin::from(theme), HeightColours::from(theme));
    let code = CodeColours::from(theme);

    let is_worn = cx.try_global() == Some(&skin)
        && cx.try_global() == Some(&heights)
        && cx.try_global() == Some(&code);

    if !is_worn {
        cx.set_global(skin);
        cx.set_global(heights);
        cx.set_global(code);
        cx.refresh_windows();
    }
}

pub fn is_dark_around(window: &Window) -> bool {
    match window.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => true,
        WindowAppearance::Light | WindowAppearance::VibrantLight => false,
    }
}

pub fn paint(colour: Colour) -> Rgba {
    rgb(colour.packed())
}

impl From<&Theme> for Skin {
    fn from(theme: &Theme) -> Self {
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
            accent_ink: paint(palette.accent_ink),
            good: paint(palette.good),
            warning: paint(palette.warning),
            danger: paint(palette.danger),
            heat: paint(palette.heat),
            ground_as_kept: palette.ground,
            is_dark: palette.text.contrast(WHITE) < palette.ground.contrast(WHITE),
            read_on_a_wash: [palette.text, palette.muted, palette.heat],
            lines: palette.lines,
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_theme::BUILT_IN;

    use super::*;

    const PICTURES: [u32; 6] = [
        0xff_8a00, 0x00_c8ff, 0xff_ffff, 0x10_1010, 0x40_e040, 0xc0_20f0,
    ];

    #[test]
    fn whatever_colour_a_picture_has_the_words_over_its_wash_can_be_read() {
        for built_in in BUILT_IN {
            let theme = built_in.theme();

            let skin = Skin::from(&theme);

            for tint in PICTURES.map(Colour::hex) {
                let wash = skin.wash_as_kept(tint);

                if wash == theme.palette.ground {
                    continue;
                }

                for ink in skin.read_on_a_wash {
                    assert!(ink.contrast(wash) >= LEAST_CONTRAST, "{}", theme.name);
                }
            }
        }
    }

    #[test]
    fn a_coloured_picture_tints_the_default_look() {
        let theme = tiller_theme::default_theme();
        let skin = Skin::from(&theme);

        assert_ne!(
            skin.wash_as_kept(Colour::hex(0xff_8a00)),
            theme.palette.ground
        );
    }
}
