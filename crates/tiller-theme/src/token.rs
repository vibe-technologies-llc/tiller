use crate::{Colour, LINES, Palette};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Token {
    Ground,
    Panel,
    Raised,
    Hover,
    Border,
    Text,
    Muted,
    Accent,
    AccentInk,
    Good,
    Warning,
    Danger,
    Heat,
    Cool,
    Low,
    Level,
    High,
    Movement,
    Extrusion,
    Macros,
    Numbers,
    Texts,
    Marks,
    Templates,
    Line(usize),
}

impl Token {
    pub const ALL: [Self; 24 + LINES] = [
        Self::Ground,
        Self::Panel,
        Self::Raised,
        Self::Hover,
        Self::Border,
        Self::Text,
        Self::Muted,
        Self::Accent,
        Self::AccentInk,
        Self::Good,
        Self::Warning,
        Self::Danger,
        Self::Heat,
        Self::Cool,
        Self::Low,
        Self::Level,
        Self::High,
        Self::Movement,
        Self::Extrusion,
        Self::Macros,
        Self::Numbers,
        Self::Texts,
        Self::Marks,
        Self::Templates,
        Self::Line(0),
        Self::Line(1),
        Self::Line(2),
        Self::Line(3),
        Self::Line(4),
        Self::Line(5),
    ];
}

impl Palette {
    pub fn colour(&self, token: Token) -> Colour {
        match token {
            Token::Ground => self.ground,
            Token::Panel => self.panel,
            Token::Raised => self.raised,
            Token::Hover => self.hover,
            Token::Border => self.border,
            Token::Text => self.text,
            Token::Muted => self.muted,
            Token::Accent => self.accent,
            Token::AccentInk => self.accent_ink,
            Token::Good => self.good,
            Token::Warning => self.warning,
            Token::Danger => self.danger,
            Token::Heat => self.heat,
            Token::Cool => self.cool,
            Token::Low => self.low,
            Token::Level => self.level,
            Token::High => self.high,
            Token::Movement => self.movement,
            Token::Extrusion => self.extrusion,
            Token::Macros => self.macros,
            Token::Numbers => self.numbers,
            Token::Texts => self.texts,
            Token::Marks => self.marks,
            Token::Templates => self.templates,
            Token::Line(line) => self.lines[line % LINES],
        }
    }

    pub fn paint(&mut self, token: Token, colour: Colour) {
        let painted = match token {
            Token::Ground => &mut self.ground,
            Token::Panel => &mut self.panel,
            Token::Raised => &mut self.raised,
            Token::Hover => &mut self.hover,
            Token::Border => &mut self.border,
            Token::Text => &mut self.text,
            Token::Muted => &mut self.muted,
            Token::Accent => &mut self.accent,
            Token::AccentInk => &mut self.accent_ink,
            Token::Good => &mut self.good,
            Token::Warning => &mut self.warning,
            Token::Danger => &mut self.danger,
            Token::Heat => &mut self.heat,
            Token::Cool => &mut self.cool,
            Token::Low => &mut self.low,
            Token::Level => &mut self.level,
            Token::High => &mut self.high,
            Token::Movement => &mut self.movement,
            Token::Extrusion => &mut self.extrusion,
            Token::Macros => &mut self.macros,
            Token::Numbers => &mut self.numbers,
            Token::Texts => &mut self.texts,
            Token::Marks => &mut self.marks,
            Token::Templates => &mut self.templates,
            Token::Line(line) => &mut self.lines[line % LINES],
        };

        *painted = colour;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::default_theme;

    #[test]
    fn every_token_is_painted_by_itself() {
        let plain = default_theme().palette;
        let paint = Colour::hex(0x0012_3456);

        for token in Token::ALL {
            let mut palette = plain;

            palette.paint(token, paint);

            for other in Token::ALL {
                let expected = if other == token {
                    paint
                } else {
                    plain.colour(other)
                };

                assert_eq!(palette.colour(other), expected, "{token:?}, {other:?}");
            }
        }
    }
}
