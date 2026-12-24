use tiller_theme::{BUILT_IN, Palette, Scheme, Theme, Token};

use super::{Look, SettingsDeed, ThemeChoice, id_of};
use crate::{Action, Icon, Reason, Session, natural};

const SHOWN_IN_A_SWATCH: [Token; 6] = [
    Token::Ground,
    Token::Raised,
    Token::Text,
    Token::Accent,
    Token::Heat,
    Token::Good,
];

#[derive(Clone, Debug, PartialEq)]
pub struct ShownThemes {
    pub words: &'static str,
    pub refused: Option<String>,
    pub rows: Vec<ThemeRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeRow {
    pub id: String,
    pub name: String,
    pub words: String,
    pub faint: Option<&'static str>,
    pub is_picked: bool,
    pub theme: Theme,
    pub deletion: Option<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeDeed {
    Change,
    Copy,
    Export,
    Delete,
}

impl ShownThemes {
    pub const TITLE: &str = "Themes";
    pub const IMPORT: &str = "Import a theme";
    pub const NOT_IMPORTED: &str = "The theme was not imported";

    pub fn not_saved(theme: &Theme) -> String {
        format!("{} was not saved", theme.name)
    }

    pub fn of(session: Option<&Session>, look: &Look, is_dark_around: bool) -> Self {
        let settings = session.map(Session::settings);
        let kept = settings.and_then(super::Settings::kept);
        let shown = look.shown(is_dark_around);

        let refused = (look.choice() == ThemeChoice::Printers)
            .then(|| why_the_printers_theme_stays(session))
            .flatten();

        let row = |id: String, theme: Theme, origin: Origin| {
            let is_shown = shown == id;

            ThemeRow {
                name: theme.name.clone(),
                words: words_of(&theme, is_shown, origin),
                faint: what_is_faint(&theme.palette).map(|_| "Some of it is hard to read"),
                is_picked: look.is_picked(&id),
                deletion: (origin == Origin::Printer).then(|| {
                    SettingsDeed::DeleteTheme {
                        id: id.clone(),
                        name: theme.name.clone(),
                    }
                    .action()
                }),
                theme,
                id,
            }
        };

        let built_in = BUILT_IN
            .into_iter()
            .map(|theme| row(id_of(theme.name), theme.theme(), Origin::App));
        let mut others: Vec<_> = kept
            .into_iter()
            .flat_map(super::KeptSettings::themes)
            .map(|(id, theme)| row(id.clone(), theme.clone(), Origin::Printer))
            .chain(
                look.copies()
                    .iter()
                    .filter(|(id, _)| look.is_picked(id))
                    .filter(|(id, _)| kept.is_none_or(|kept| !kept.themes().contains_key(*id)))
                    .map(|(id, theme)| row(id.clone(), theme.clone(), Origin::Device)),
            )
            .collect();

        others.sort_by(|one, other| natural::by_name(&one.name, &other.name));

        Self {
            words: look.choice().words(),
            refused,
            rows: built_in.chain(others).collect(),
        }
    }
}

fn why_the_printers_theme_stays(session: Option<&Session>) -> Option<String> {
    let reason = match session {
        Some(session) => session.refuses_new_settings(),
        None => Some(Reason::NotConnected),
    };

    reason.map(|reason| reason.to_string())
}

impl ThemeRow {
    pub fn deeds(&self) -> Vec<ThemeDeed> {
        ThemeDeed::ALL
            .into_iter()
            .filter(|deed| self.is_kept() || !deed.is_only_for_kept())
            .collect()
    }

    pub fn deeds_label(&self) -> String {
        format!("More of {}", self.name)
    }

    pub fn swatch(&self) -> [tiller_theme::Colour; SHOWN_IN_A_SWATCH.len()] {
        SHOWN_IN_A_SWATCH.map(|token| self.theme.palette.colour(token))
    }

    pub fn is_kept(&self) -> bool {
        self.deletion.is_some()
    }

    pub fn spoken(&self) -> String {
        match self.faint {
            Some(faint) => format!("{}. {}. {faint}", self.name, self.words),
            None => format!("{}. {}", self.name, self.words),
        }
    }
}

impl ThemeDeed {
    const ALL: [Self; 4] = [Self::Change, Self::Copy, Self::Export, Self::Delete];

    pub fn label(self) -> &'static str {
        match self {
            Self::Change => "Change it",
            Self::Copy => "Make one like it",
            Self::Export => "Save it as a file",
            Self::Delete => "Delete",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Change => Icon::Pencil,
            Self::Copy => Icon::Plus,
            Self::Export => Icon::Download,
            Self::Delete => Icon::Bin,
        }
    }

    fn is_only_for_kept(self) -> bool {
        matches!(self, Self::Change | Self::Delete)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    App,
    Printer,
    Device,
}

fn words_of(theme: &Theme, is_shown: bool, origin: Origin) -> String {
    let scheme = match theme.scheme {
        Scheme::Dark => "Dark",
        Scheme::Light => "Light",
    };
    let shown = is_shown.then_some("shown now");
    let origin = match origin {
        Origin::App => None,
        Origin::Printer => Some("kept with the printer"),
        Origin::Device => Some("kept on this device alone"),
    };

    [Some(scheme), origin, shown]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn what_is_faint(palette: &Palette) -> Option<String> {
    let faint: Vec<_> = palette
        .faint()
        .into_iter()
        .map(|faint| {
            format!(
                "{} on {}",
                name_of(faint.ink),
                name_of(faint.surface).to_lowercase()
            )
        })
        .chain((!palette.reads_on_every_height()).then(|| "The numbers on a bed".to_owned()))
        .collect();

    (!faint.is_empty()).then(|| format!("Hard to read: {}.", faint.join(", ")))
}

pub(super) fn name_of(token: Token) -> String {
    match token {
        Token::Ground => "Background",
        Token::Panel => "Cards",
        Token::Raised => "Fields and buttons",
        Token::Hover => "Under the pointer",
        Token::Border => "Borders",
        Token::Text => "Words",
        Token::Muted => "Quiet words",
        Token::Accent => "Accent",
        Token::AccentInk => "Words on the accent",
        Token::Good => "Good",
        Token::Warning => "Warning",
        Token::Danger => "Danger and the stop",
        Token::Heat => "Heaters",
        Token::Cool => "Fans and cooling",
        Token::Low => "Low spots of a bed",
        Token::Level => "Level spots of a bed",
        Token::High => "High spots of a bed",
        Token::Movement => "Moves in code",
        Token::Extrusion => "Filament in code",
        Token::Macros => "Macros in code",
        Token::Numbers => "Numbers in code",
        Token::Texts => "Texts in code",
        Token::Marks => "Marks of a slicer in code",
        Token::Templates => "Templates in code",
        Token::Line(line) => return format!("Line {} of a chart", line + 1),
    }
    .to_owned()
}
