use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tiller_theme::{GLACIER, SNOWFIELD, Scheme, Theme, built_in, default_theme};

use super::{Settings, SettingsDeed, id_of, theme};
use crate::Action;

const PRINTERS: &str = "printer";
const SYSTEM: &str = "system";
const ONE: &str = "one";

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    Printers,
    System,
    One,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "KeptLook", into = "KeptLook")]
pub struct Look {
    choice: ThemeChoice,
    light: String,
    dark: String,
    one: String,
    printers: String,
    copies: BTreeMap<String, Theme>,
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct KeptLook {
    shows: String,
    light: String,
    dark: String,
    one: String,
    printers: String,
    copies: BTreeMap<String, Value>,
}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::Printers, Self::System, Self::One];
    pub const LABEL: &str = "This device shows";

    pub fn label(self) -> &'static str {
        match self {
            Self::Printers => "The printer's",
            Self::System => "Light and dark",
            Self::One => "Its own",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Printers => {
                "The theme kept with the printer. What is picked here changes in every app that \
                 shows it."
            }

            Self::System => {
                "One light and one dark theme, going with this device. Pick one of each."
            }

            Self::One => "A theme of this device alone. What is picked here changes nowhere else.",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Printers => PRINTERS,
            Self::System => SYSTEM,
            Self::One => ONE,
        }
    }

    fn of_a_slug(slug: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|choice| choice.slug() == slug)
            .unwrap_or_default()
    }
}

impl Look {
    pub fn read(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn written(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn choice(&self) -> ThemeChoice {
        self.choice
    }

    pub fn theme(&self, is_dark_around: bool) -> Theme {
        self.theme_of(self.shown(is_dark_around))
            .unwrap_or_else(default_theme)
    }

    pub fn choose(&mut self, choice: ThemeChoice, is_dark_around: bool) {
        if choice == ThemeChoice::One {
            self.one = self.shown(is_dark_around).to_owned();
        }

        self.choice = choice;
    }

    pub fn pick(&mut self, id: &str, theme: &Theme) -> Option<Action> {
        let slot = match (self.choice, theme.scheme) {
            (ThemeChoice::Printers, _) => {
                let for_all = SettingsDeed::ThemeForAll {
                    id: id.to_owned(),
                    name: theme.name.clone(),
                };

                return Some(for_all.action());
            }

            (ThemeChoice::System, Scheme::Light) => &mut self.light,
            (ThemeChoice::System, Scheme::Dark) => &mut self.dark,
            (ThemeChoice::One, _) => &mut self.one,
        };

        id.clone_into(slot);
        self.copies.insert(id.to_owned(), theme.clone());
        self.keep_only_what_is_used();
        None
    }

    pub fn follow(&mut self, settings: &Settings) -> bool {
        let Some(kept) = settings.kept() else {
            return false;
        };
        let before = self.clone();

        kept.theme_for_all()
            .filter(|id| settings.theme(id).is_some())
            .map_or_else(usual_dark, ToOwned::to_owned)
            .clone_into(&mut self.printers);

        for id in self.used() {
            if let Some(theme) = kept.themes().get(&id) {
                self.copies.insert(id, theme.clone());
            }
        }

        self.keep_only_what_is_used();
        *self != before
    }

    pub(super) fn is_picked(&self, id: &str) -> bool {
        match self.choice {
            ThemeChoice::Printers => self.printers == id,
            ThemeChoice::System => self.light == id || self.dark == id,
            ThemeChoice::One => self.one == id,
        }
    }

    pub(super) fn copies(&self) -> &BTreeMap<String, Theme> {
        &self.copies
    }

    pub(super) fn shown(&self, is_dark_around: bool) -> &str {
        match self.choice {
            ThemeChoice::Printers => &self.printers,
            ThemeChoice::System if is_dark_around => &self.dark,
            ThemeChoice::System => &self.light,
            ThemeChoice::One => &self.one,
        }
    }

    fn theme_of(&self, id: &str) -> Option<Theme> {
        built_in(id).or_else(|| self.copies.get(id).cloned())
    }

    fn used(&self) -> [String; 4] {
        [&self.light, &self.dark, &self.one, &self.printers].map(Clone::clone)
    }

    fn keep_only_what_is_used(&mut self) {
        let used = self.used();

        self.copies
            .retain(|id, _| used.contains(id) && built_in(id).is_none());
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            choice: ThemeChoice::default(),
            light: usual_light(),
            dark: usual_dark(),
            one: usual_dark(),
            printers: usual_dark(),
            copies: BTreeMap::new(),
        }
    }
}

impl Default for KeptLook {
    fn default() -> Self {
        Look::default().into()
    }
}

impl From<Look> for KeptLook {
    fn from(look: Look) -> Self {
        let copies = look
            .copies
            .into_iter()
            .filter_map(|(id, theme)| Some((id, serde_json::to_value(theme).ok()?)))
            .collect();

        Self {
            shows: look.choice.slug().to_owned(),
            light: look.light,
            dark: look.dark,
            one: look.one,
            printers: look.printers,
            copies,
        }
    }
}

impl From<KeptLook> for Look {
    fn from(kept: KeptLook) -> Self {
        let copies = kept
            .copies
            .into_iter()
            .filter_map(|(id, copy)| Some((id, theme::kept(&copy)?)))
            .collect();

        Self {
            choice: ThemeChoice::of_a_slug(&kept.shows),
            light: kept.light,
            dark: kept.dark,
            one: kept.one,
            printers: kept.printers,
            copies,
        }
    }
}

fn usual_dark() -> String {
    id_of(GLACIER.name)
}

fn usual_light() -> String {
    id_of(SNOWFIELD.name)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_theme::{Colour, Token};

    use super::*;
    use crate::settings::KeptSettings;

    fn settings(raw: Value) -> Settings {
        let mut settings = Settings::default();

        assert!(settings.reading.asks());

        settings.reading.took(Ok(KeptSettings::read(raw)));
        settings
    }

    fn nord() -> Theme {
        Theme {
            name: "Nord".to_owned(),
            ..default_theme()
        }
    }

    #[test]
    fn a_device_shows_the_theme_of_the_printer_until_it_is_told_otherwise() {
        let mut look = Look::default();
        let printers = settings(json!({"theme": "nord", "themes": {"nord": nord()}}));

        assert_eq!(look.theme(true), default_theme());
        assert!(look.follow(&printers));
        assert!(!look.follow(&printers));
        assert_eq!(look.theme(false), nord());

        look.choose(ThemeChoice::One, true);

        assert_eq!(look.theme(true), nord());
        assert_eq!(look.pick("fjord", &built_in("fjord").unwrap()), None);
        assert_eq!(look.theme(true).name, "Fjord");
        assert!(!look.follow(&printers));
    }

    #[test]
    fn a_device_that_goes_with_the_system_has_a_theme_for_the_light_and_one_for_the_dark() {
        let mut look = Look::default();

        look.choose(ThemeChoice::System, true);

        assert_eq!(look.theme(true).name, "Glacier");
        assert_eq!(look.theme(false).name, "Snowfield");
        assert_eq!(look.pick("nord", &nord()), None);
        assert_eq!(look.theme(true), nord());
        assert_eq!(look.theme(false).name, "Snowfield");
    }

    #[test]
    fn a_picked_theme_is_shown_before_the_printer_answers_and_when_it_is_deleted_there() {
        let mut look = Look::default();

        look.choose(ThemeChoice::One, true);
        look.pick("nord", &nord());

        let mut again = Look::read(&look.written());

        assert_eq!(again, look);
        assert!(!again.follow(&settings(json!(null))));
        assert_eq!(again.theme(true), nord());

        let mut paler = nord();

        paler.palette.paint(Token::Accent, Colour::hex(0x0088_c0d0));

        assert!(again.follow(&settings(json!({"themes": {"nord": paler}}))));
        assert_eq!(again.theme(true), paler);
    }

    #[test]
    fn a_look_kept_by_another_version_is_read_as_far_as_it_is_known() {
        let kept = json!({"shows": "one", "one": "nord", "copies": {"nord": 3}, "contrast": 2});
        let look = Look::read(&kept.to_string());

        assert_eq!(look.choice(), ThemeChoice::One);
        assert_eq!(look.theme(true), default_theme());
        assert_eq!(Look::read("no look"), Look::default());
        assert_eq!(
            Look::read(r#"{"shows": "a-later-one"}"#).choice(),
            ThemeChoice::Printers
        );
    }
}
