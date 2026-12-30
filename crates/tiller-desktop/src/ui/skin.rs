use gpui::{
    App, BoxShadow, Global, Pixels, Rgba, StatefulInteractiveElement, Styled, Window,
    WindowAppearance, px, rgb,
};
use tiller_client::{CodeInk, ConsoleInk, Tone};
use tiller_theme::{Colour, HEIGHTS, LINES, Theme, Wash};

const BACKDROP: f32 = 0.8;
const SELECTION: f32 = 0.35;
const REFUSED: f32 = 0.5;
const SHEET_RADIUS: Pixels = px(16.0);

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
    lifted: Colour,
    pressed: Colour,
    accent_pressed: Colour,
    wash: Wash,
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
        paint(self.lifted)
    }

    pub fn pressed(self) -> Rgba {
        paint(self.pressed)
    }

    pub fn accent_pressed(self) -> Rgba {
        paint(self.accent_pressed)
    }

    pub fn wash(self, tint: Colour) -> Rgba {
        paint(self.wash.of(tint))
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

pub trait Gives: StatefulInteractiveElement {
    fn gives_when_held(self, skin: Skin) -> Self {
        self.active(move |held| held.bg(skin.pressed()).text_color(skin.text))
    }
}

impl<E: StatefulInteractiveElement> Gives for E {}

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
            lifted: palette.lifted(),
            pressed: palette.pressed(),
            accent_pressed: palette.accent_pressed(),
            wash: Wash::from(palette),
            lines: palette.lines,
        }
    }
}
