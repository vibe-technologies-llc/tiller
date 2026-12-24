use tiller_theme::{Colour, Scheme, Theme, Token};

use super::{
    LONGEST_NAME, SettingsDeed,
    shown_themes::{name_of, what_is_faint},
    theme::under_a_free_name,
};
use crate::{Action, Session, ThemeRow, readable::readable};

const SURFACES: [Token; 5] = [
    Token::Ground,
    Token::Panel,
    Token::Raised,
    Token::Hover,
    Token::Border,
];
const WORDS: [Token; 4] = [Token::Text, Token::Muted, Token::Accent, Token::AccentInk];
const STATES: [Token; 5] = [
    Token::Good,
    Token::Warning,
    Token::Danger,
    Token::Heat,
    Token::Cool,
];
const HEIGHTS: [Token; 3] = [Token::Low, Token::Level, Token::High];
const CODE: [Token; 7] = [
    Token::Movement,
    Token::Extrusion,
    Token::Macros,
    Token::Numbers,
    Token::Texts,
    Token::Marks,
    Token::Templates,
];
const LINES: [Token; 6] = [
    Token::Line(0),
    Token::Line(1),
    Token::Line(2),
    Token::Line(3),
    Token::Line(4),
    Token::Line(5),
];

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeForm {
    id: Option<String>,
    theme: Theme,
    name: String,
    texts: Vec<(Token, String)>,
    was_entered: bool,
}

impl ThemeForm {
    pub const NAME: &str = "Name";
    pub const SCHEME: &str = "Meant for";
    pub const SCHEMES: [(Scheme, &str); 2] =
        [(Scheme::Dark, "The dark"), (Scheme::Light, "The light")];
    pub const ABOUT: &str = "Colours are written as #rrggbb. The theme is kept with the printer, \
                             for every app.";
    pub const NOT_A_COLOUR: &str = "Written as #rrggbb";
    pub const SAVE: &str = "Save";
    pub const BACK: &str = "Back";
    pub const GROUPS: [(&str, &[Token]); 6] = [
        ("Surfaces", &SURFACES),
        ("Words and what can be pressed", &WORDS),
        ("States", &STATES),
        ("The bed", &HEIGHTS),
        ("Code", &CODE),
        ("Charts", &LINES),
    ];

    pub fn of(row: &ThemeRow) -> Self {
        Self::with(Some(row.id.clone()), row.theme.clone())
    }

    pub fn like(session: &Session, row: &ThemeRow) -> Self {
        let theme = session.settings().kept().map_or_else(
            || row.theme.clone(),
            |kept| under_a_free_name(kept, &row.theme),
        );

        Self::with(None, theme)
    }

    fn with(id: Option<String>, theme: Theme) -> Self {
        Self {
            id,
            name: theme.name.clone(),
            texts: Token::ALL
                .into_iter()
                .map(|token| (token, theme.palette.colour(token).to_string()))
                .collect(),
            theme,
            was_entered: false,
        }
    }

    pub fn title(&self) -> &'static str {
        if self.id.is_some() {
            "Change the theme"
        } else {
            "A theme of your own"
        }
    }

    pub fn label(token: Token) -> String {
        name_of(token)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn type_name(&mut self, name: String) {
        self.name = name;
        self.was_entered = false;
    }

    pub fn scheme(&self) -> Scheme {
        self.theme.scheme
    }

    pub fn choose_scheme(&mut self, scheme: Scheme) {
        self.theme.scheme = scheme;
        self.was_entered = false;
    }

    pub fn text(&self, token: Token) -> &str {
        self.texts
            .iter()
            .find(|(known, _)| *known == token)
            .map_or("", |(_, text)| text.as_str())
    }

    pub fn type_colour(&mut self, token: Token, text: String) {
        if let Some(colour) = read(&text) {
            self.theme.palette.paint(token, colour);
        }

        if let Some((_, known)) = self.texts.iter_mut().find(|(known, _)| *known == token) {
            *known = text;
        }

        self.was_entered = false;
    }

    pub fn colour(&self, token: Token) -> Colour {
        self.theme.palette.colour(token)
    }

    pub fn colour_problem(&self, token: Token) -> Option<&'static str> {
        (self.was_entered && read(self.text(token)).is_none()).then_some(Self::NOT_A_COLOUR)
    }

    pub fn preview(&self) -> &Theme {
        &self.theme
    }

    pub fn faint(&self) -> Option<String> {
        what_is_faint(&self.theme.palette)
    }

    pub fn problem(&self, session: &Session) -> Option<String> {
        if !self.was_entered || !self.is_every_colour_one() {
            return None;
        }

        let offer = session.offer(&self.action());

        offer.reason().map(ToString::to_string)
    }

    pub fn enter(&mut self, session: &Session) -> Option<Action> {
        self.was_entered = true;

        let action = self.action();

        (self.is_every_colour_one() && session.offer(&action).is_offered()).then_some(action)
    }

    fn is_every_colour_one(&self) -> bool {
        self.texts.iter().all(|(_, text)| read(text).is_some())
    }

    fn action(&self) -> Action {
        SettingsDeed::KeepTheme {
            id: self.id.clone(),
            theme: Theme {
                name: readable(&self.name, LONGEST_NAME),
                ..self.theme.clone()
            },
        }
        .action()
    }
}

fn read(text: &str) -> Option<Colour> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);

    format!("#{digits}").parse().ok()
}
