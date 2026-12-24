use serde_json::Value;
use tiller_theme::{Theme, ThemeError};

use super::{LONGEST_NAME, SettingsDeed, SettingsReason, first_free, kept::KeptSettings};
use crate::{Reason, Session, readable::readable};

const WITHOUT_A_NAME: &str = "Theme";
const ENDING: &str = "toml";

pub(super) fn kept(value: &Value) -> Option<Theme> {
    let theme: Theme = serde_json::from_value(value.clone()).ok()?;

    theme.palette.shows_the_stop().then(|| named(&theme))
}

pub(super) fn named(theme: &Theme) -> Theme {
    let name = match readable(&theme.name, LONGEST_NAME) {
        name if name.is_empty() => WITHOUT_A_NAME.to_owned(),
        name => name,
    };

    Theme {
        name,
        ..theme.clone()
    }
}

pub fn take_in_a_theme(session: &Session, file: &[u8]) -> Result<SettingsDeed, String> {
    let theme = read(file)?;
    let kept = session
        .settings()
        .kept()
        .ok_or_else(|| Reason::from(SettingsReason::NotRead).to_string())?;

    if kept.themes().values().any(|known| *known == theme) {
        return Err(Reason::AlreadyThere(theme.name).to_string());
    }

    Ok(SettingsDeed::KeepTheme {
        id: None,
        theme: under_a_free_name(kept, &theme),
    })
}

pub(super) fn under_a_free_name(kept: &KeptSettings, theme: &Theme) -> Theme {
    let name = first_free(&theme.name, |name| {
        kept.name_of_a_theme_is_taken(name, None)
    });

    Theme {
        name,
        ..theme.clone()
    }
}

pub fn file_name_of_a_theme(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|sign| if sign.is_alphanumeric() { sign } else { '-' })
        .collect();

    format!("{}.{ENDING}", plain.trim_matches('-'))
}

fn read(file: &[u8]) -> Result<Theme, String> {
    let too_large = || "That file is too large to be a theme".to_owned();

    if file.len() > Theme::LARGEST_FILE {
        return Err(too_large());
    }

    let text = std::str::from_utf8(file).map_err(|_| "That file is no text".to_owned())?;
    let theme = Theme::from_toml(text).map_err(|problem| match problem {
        ThemeError::TooLarge { .. } => too_large(),

        ThemeError::Unreadable(problem) => {
            format!("That file is no theme: {}", first_line(problem.message()))
        }

        problem => format!("That file is no theme: {problem}"),
    })?;

    if theme.palette.shows_the_stop() {
        Ok(named(&theme))
    } else {
        Err(Reason::from(SettingsReason::HidesTheStop).to_string())
    }
}

fn first_line(problem: &str) -> &str {
    problem.lines().next().unwrap_or(problem)
}
