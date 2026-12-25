use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Look, ThemeChoice};
use tiller_theme::Scheme;

use crate::{PrinterConnection, ShownToken};

const OFFERED: [(ThemeChoice, &str); 2] = [
    (
        ThemeChoice::Printers,
        "The theme kept with the printer, as its other apps show it.",
    ),
    (
        ThemeChoice::System,
        "A light and a dark theme, going with this device.",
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
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLookChoice {
    pub label: String,
    pub words: String,
    pub is_on: bool,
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
