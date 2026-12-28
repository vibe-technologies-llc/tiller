use crate::{Colour, Palette};

const LEAST_CONTRAST: f64 = 4.5;
const STRONGEST_WASH: f64 = 0.62;
const WASH_STEP: f64 = 0.04;
const LIFT_IN_THE_DARK: f64 = 0.12;
const LIFT_IN_THE_LIGHT: f64 = 0.45;
const WHITE: Colour = Colour::hex(0x00ff_ffff);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wash {
    ground: Colour,
    is_dark: bool,
    read_on_it: [Colour; 5],
}

impl Wash {
    #[must_use]
    pub fn under_links(palette: &Palette) -> Self {
        Self {
            read_on_it: [
                palette.text,
                palette.muted,
                palette.heat,
                palette.accent,
                palette.danger,
            ],
            ..Self::from(palette)
        }
    }

    #[must_use]
    pub fn of(self, tint: Colour) -> Colour {
        let lift = if self.is_dark {
            LIFT_IN_THE_DARK
        } else {
            LIFT_IN_THE_LIGHT
        };
        let lifted = tint.towards(WHITE, lift);
        let reads_on = |wash: Colour| {
            self.read_on_it
                .into_iter()
                .all(|ink| ink.contrast(wash) >= LEAST_CONTRAST)
        };

        let mut share = STRONGEST_WASH;

        while share > 0.0 {
            let wash = self.ground.towards(lifted, share);

            if reads_on(wash) {
                return wash;
            }

            share -= WASH_STEP;
        }

        self.ground
    }
}

impl From<&Palette> for Wash {
    fn from(palette: &Palette) -> Self {
        Self {
            ground: palette.ground,
            is_dark: palette.text.contrast(WHITE) < palette.ground.contrast(WHITE),
            read_on_it: [
                palette.text,
                palette.muted,
                palette.heat,
                palette.text,
                palette.text,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BUILT_IN, default_theme};

    const PICTURES: [u32; 6] = [
        0xff_8a00, 0x00_c8ff, 0xff_ffff, 0x10_1010, 0x40_e040, 0xc0_20f0,
    ];

    #[test]
    fn whatever_colour_a_picture_has_the_words_over_its_wash_can_be_read() {
        for built_in in BUILT_IN {
            let theme = built_in.theme();
            let palette = theme.palette;

            let wash = Wash::from(&palette);

            for tint in PICTURES.map(Colour::hex) {
                let washed = wash.of(tint);

                if washed == palette.ground {
                    continue;
                }

                for ink in [palette.text, palette.muted, palette.heat] {
                    assert!(ink.contrast(washed) >= LEAST_CONTRAST, "{}", theme.name);
                }
            }
        }
    }

    #[test]
    fn under_links_the_accent_and_danger_can_be_read_over_the_wash_too() {
        for built_in in BUILT_IN {
            let theme = built_in.theme();
            let palette = theme.palette;

            let wash = Wash::under_links(&palette);

            for tint in PICTURES.map(Colour::hex) {
                let washed = wash.of(tint);

                for ink in [
                    palette.text,
                    palette.muted,
                    palette.heat,
                    palette.accent,
                    palette.danger,
                ] {
                    assert!(
                        washed == palette.ground || ink.contrast(washed) >= LEAST_CONTRAST,
                        "{}",
                        theme.name
                    );
                }
            }

            assert_ne!(
                wash.of(Colour::hex(0xff_8a00)),
                palette.ground,
                "{}",
                theme.name
            );
        }
    }

    #[test]
    fn a_coloured_picture_tints_the_default_look() {
        let palette = default_theme().palette;
        let wash = Wash::from(&palette);

        assert_ne!(wash.of(Colour::hex(0xff_8a00)), palette.ground);
    }
}
