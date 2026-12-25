use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Look, ShownThemes, ThemeChoice, ThemeRow};
use tiller_theme::Scheme;

use crate::{Pressed, PrinterConnection, ShownToken};

const OFFERED: [(ThemeChoice, &str); 3] = [
    (
        ThemeChoice::Printers,
        "The theme kept with the printer, as its other apps show it.",
    ),
    (
        ThemeChoice::System,
        "A light and a dark theme, going with this device.",
    ),
    (
        ThemeChoice::One,
        "One theme for this device alone, whatever the printer shows.",
    ),
];

#[derive(Debug, uniffi::Object)]
pub struct PrinterLook(Mutex<Look>);

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownPalette {
    pub name: String,
    pub is_dark: bool,
    pub tokens: Vec<ShownToken>,
    pub lines: Vec<String>,
    pub heights: Vec<String>,
    pub height_ink: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLookChoice {
    pub label: String,
    pub words: String,
    pub is_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownDeviceThemes {
    pub title: String,
    pub words: String,
    pub refused: Option<String>,
    pub rows: Vec<ShownDeviceTheme>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownDeviceTheme {
    pub id: String,
    pub name: String,
    pub words: String,
    pub spoken: String,
    pub is_picked: bool,
    pub tokens: Vec<ShownToken>,
}

impl From<ThemeRow> for ShownDeviceTheme {
    fn from(row: ThemeRow) -> Self {
        Self {
            spoken: row.spoken(),
            tokens: ShownToken::all_of(&row.theme.palette),
            id: row.id,
            name: row.name,
            words: row.words,
            is_picked: row.is_picked,
        }
    }
}

#[uniffi::export]
impl PrinterLook {
    #[uniffi::constructor]
    pub fn from_what_was_kept(text: String) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Look::read(&text))))
    }

    pub fn to_be_kept(&self) -> String {
        self.0.lock().written()
    }

    pub fn palette(&self, is_dark_around: bool) -> ShownPalette {
        let theme = self.0.lock().theme(is_dark_around);

        ShownPalette {
            is_dark: theme.scheme == Scheme::Dark,
            tokens: ShownToken::all_of(&theme.palette),
            lines: theme
                .palette
                .lines
                .iter()
                .map(ToString::to_string)
                .collect(),
            heights: theme
                .palette
                .heights()
                .iter()
                .map(ToString::to_string)
                .collect(),
            height_ink: theme.palette.height_ink().to_string(),
            name: theme.name,
        }
    }

    pub fn title(&self) -> String {
        ThemeChoice::LABEL.to_owned()
    }

    pub fn choices(&self) -> Vec<ShownLookChoice> {
        let chosen = self.0.lock().choice();

        OFFERED
            .map(|(choice, words)| ShownLookChoice {
                label: choice.label().to_owned(),
                words: words.to_owned(),
                is_on: choice == chosen,
            })
            .into()
    }

    pub fn choose(&self, index: u32, is_dark_around: bool) {
        let choice = usize::try_from(index)
            .ok()
            .and_then(|index| OFFERED.get(index));

        if let Some((choice, _)) = choice {
            self.0.lock().choose(*choice, is_dark_around);
        }
    }

    pub fn themes(
        &self,
        printer: Arc<PrinterConnection>,
        is_dark_around: bool,
    ) -> ShownDeviceThemes {
        let shown = printer
            .shown_with(|session| ShownThemes::of(Some(session), &self.0.lock(), is_dark_around));

        ShownDeviceThemes {
            title: ShownThemes::TITLE.to_owned(),
            words: shown.words.to_owned(),
            refused: shown.refused,
            rows: shown.rows.into_iter().map(Into::into).collect(),
        }
    }

    pub fn pick(&self, printer: Arc<PrinterConnection>, id: String) -> Option<Pressed> {
        let for_all = printer.shown_with(|session| {
            let mut look = self.0.lock();

            let row = ShownThemes::of(Some(session), &look, false)
                .rows
                .into_iter()
                .find(|row| row.id == id)?;

            look.pick(&row.id, &row.theme)
        })?;

        Some(printer.press_made_here(for_all))
    }

    pub fn follow(&self, printer: Arc<PrinterConnection>) -> bool {
        printer.shown_with(|session| self.0.lock().follow(session.settings()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_dark(look: &PrinterLook, is_dark_around: bool) -> bool {
        look.palette(is_dark_around).is_dark
    }

    #[test]
    fn a_phone_is_dark_like_the_printer_until_it_is_told_to_go_with_the_system() {
        let look = PrinterLook::from_what_was_kept(String::new());

        assert_eq!(look.palette(false).name, "Glacier");
        assert!(is_dark(&look, false));

        look.choose(1, true);

        let kept = PrinterLook::from_what_was_kept(look.to_be_kept());

        assert!(kept.choices()[1].is_on);
        assert!(
            kept.choices()
                .iter()
                .all(|choice| !choice.words.to_lowercase().contains("pick"))
        );
        assert!(is_dark(&kept, true));
        assert!(!is_dark(&kept, false));
    }

    #[test]
    fn a_choice_that_is_not_offered_changes_nothing() {
        let look = PrinterLook::from_what_was_kept("{".to_owned());
        let before = look.to_be_kept();

        look.choose(7, true);

        assert_eq!(look.to_be_kept(), before);
    }
}
