use crate::{Colour, Palette, Token};

const READABLE: f64 = 4.5;
const SEEN: f64 = 3.0;
const SURFACES: [Token; 4] = [Token::Ground, Token::Panel, Token::Raised, Token::Hover];
const INKS: [Token; 15] = [
    Token::Text,
    Token::Muted,
    Token::Accent,
    Token::Good,
    Token::Warning,
    Token::Danger,
    Token::Heat,
    Token::Cool,
    Token::Movement,
    Token::Extrusion,
    Token::Macros,
    Token::Numbers,
    Token::Texts,
    Token::Marks,
    Token::Templates,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faint {
    pub ink: Token,
    pub surface: Token,
    pub contrast: f64,
}

impl Palette {
    pub fn faint(&self) -> Vec<Faint> {
        let inks = INKS.map(|ink| (ink, &SURFACES[..], READABLE));
        let lines = Token::ALL
            .into_iter()
            .filter(|token| matches!(token, Token::Line(_)))
            .map(|line| (line, &[Token::Panel][..], SEEN));

        inks.into_iter()
            .chain([(Token::AccentInk, &[Token::Accent][..], READABLE)])
            .chain(lines)
            .filter_map(|(ink, surfaces, least)| {
                self.worst(ink, surfaces)
                    .filter(|worst| worst.contrast < least)
            })
            .collect()
    }

    pub fn reads_on_every_height(&self) -> bool {
        let ink = self.height_ink();

        self.heights()
            .into_iter()
            .all(|height| ink.contrast(height) >= READABLE)
    }

    pub fn shows_the_stop(&self) -> bool {
        [self.ground, self.panel]
            .into_iter()
            .all(|beside: Colour| self.danger.contrast(beside) >= SEEN)
    }

    fn worst(&self, ink: Token, surfaces: &[Token]) -> Option<Faint> {
        surfaces
            .iter()
            .map(|&surface| Faint {
                ink,
                surface,
                contrast: self.colour(ink).contrast(self.colour(surface)),
            })
            .min_by(|one, other| one.contrast.total_cmp(&other.contrast))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BUILT_IN, default_theme};

    #[test]
    fn a_faint_ink_is_named_once_with_the_surface_it_is_worst_on() {
        let mut palette = default_theme().palette;

        palette.paint(Token::Muted, palette.hover.towards(palette.text, 0.1));
        palette.paint(Token::Line(2), palette.panel);

        let faint: Vec<_> = palette
            .faint()
            .into_iter()
            .map(|faint| (faint.ink, faint.surface))
            .collect();

        assert_eq!(
            faint,
            [(Token::Muted, Token::Hover), (Token::Line(2), Token::Panel)]
        );
    }

    #[test]
    fn a_stop_that_melts_into_what_is_around_it_is_not_shown() {
        assert!(BUILT_IN.iter().all(|theme| theme.palette.shows_the_stop()));

        for beside in [Token::Ground, Token::Panel] {
            let mut palette = default_theme().palette;

            palette.paint(beside, palette.danger.towards(palette.ground, 0.2));

            assert!(!palette.shows_the_stop(), "{beside:?}");
        }
    }
}
