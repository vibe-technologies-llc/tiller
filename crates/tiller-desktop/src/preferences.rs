use std::path::Path;

use gpui::{App, Global};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tiller_client::{FileLayout, Likeness, Look, Page, TidingKind};
use tiller_link::{Address, Authorities, AuthorityError, LinkError};

use crate::error::DesktopError;

const SUPPORTED: u32 = 12;

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Preferences {
    #[serde(
        default,
        deserialize_with = "page_of_a_slug",
        serialize_with = "slug_of_a_page"
    )]
    pub page: Page,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<SavedAddress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowSize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub assistant: bool,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub scrollbars: Scrollbars,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub emergency_stop: StopPress,
    #[serde(default, skip_serializing_if = "is_usual")]
    pub files: FileLayout,
    #[serde(default, skip_serializing_if = "is_the_usual_look")]
    pub look: Look,
    #[serde(default, skip_serializing_if = "Background::is_usual")]
    pub background: Background,
    #[serde(default)]
    pub printers: Vec<SavedPrinter>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Background {
    pub stays_in_the_tray: bool,
    pub said_that_it_stays: bool,
    pub tells: bool,
    pub tells_finished: bool,
    pub tells_failed: bool,
    pub tells_paused: bool,
    pub tells_filament_out: bool,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SavedPrinter {
    pub name: String,
    pub address: SavedAddress,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_outside: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<SavedAddress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declined: Option<SavedAddress>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_key: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_pass: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likeness: Option<Likeness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declined_move: Option<SavedAddress>,
    #[serde(default, skip_serializing_if = "Allowed::is_usual")]
    pub assistant: Allowed,
    #[serde(default, skip_serializing_if = "is_false")]
    pub assistant_gcode: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashboard: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Allowed {
    Nothing,
    #[default]
    Reading,
    Asking,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scrollbars {
    #[default]
    On,
    AutoHide,
    Off,
}

impl Global for Scrollbars {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StopPress {
    #[default]
    OneClick,
    AskFirst,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SavedAddress(pub Address);

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct WindowSize {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub is_maximised: bool,
}

#[derive(Deserialize)]
struct Stamp {
    version: u32,
}

#[derive(Serialize)]
struct Stamped<'a> {
    version: u32,
    #[serde(flatten)]
    preferences: &'a Preferences,
}

impl TryFrom<String> for SavedAddress {
    type Error = LinkError;

    fn try_from(text: String) -> Result<Self, LinkError> {
        text.parse().map(Self)
    }
}

impl From<SavedAddress> for String {
    fn from(SavedAddress(address): SavedAddress) -> Self {
        address.to_string()
    }
}

impl Default for Background {
    fn default() -> Self {
        Self {
            stays_in_the_tray: true,
            said_that_it_stays: false,
            tells: true,
            tells_finished: true,
            tells_failed: true,
            tells_paused: true,
            tells_filament_out: true,
        }
    }
}

impl Background {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_told(&self, kind: TidingKind) -> bool {
        match kind {
            TidingKind::Finished => self.tells_finished,
            TidingKind::Failed => self.tells_failed,
            TidingKind::Paused => self.tells_paused,
            TidingKind::FilamentOut => self.tells_filament_out,
        }
    }

    pub fn tell(&mut self, kind: TidingKind, is_told: bool) {
        *match kind {
            TidingKind::Finished => &mut self.tells_finished,
            TidingKind::Failed => &mut self.tells_failed,
            TidingKind::Paused => &mut self.tells_paused,
            TidingKind::FilamentOut => &mut self.tells_filament_out,
        } = is_told;
    }
}

impl Allowed {
    pub const ALL: [Self; 3] = [Self::Nothing, Self::Reading, Self::Asking];

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}

impl Scrollbars {
    pub const ALL: [Self; 3] = [Self::On, Self::AutoHide, Self::Off];

    pub fn label(self) -> &'static str {
        match self {
            Self::On => "On",
            Self::AutoHide => "Auto-hide",
            Self::Off => "Off",
        }
    }

    pub fn of(cx: &App) -> Self {
        cx.try_global().copied().unwrap_or_default()
    }

    pub fn apply(self, cx: &mut App) {
        if Self::of(cx) != self {
            cx.set_global(self);
            cx.refresh_windows();
        }
    }
}

impl StopPress {
    pub const ALL: [Self; 2] = [Self::OneClick, Self::AskFirst];

    pub fn label(self) -> &'static str {
        match self {
            Self::OneClick => "One click",
            Self::AskFirst => "Ask first",
        }
    }
}

impl SavedPrinter {
    pub fn new(name: String, address: Address) -> Self {
        Self {
            name,
            address: SavedAddress(address),
            is_outside: false,
            other: None,
            declined: None,
            has_key: false,
            has_pass: false,
            likeness: None,
            uuid: None,
            declined_move: None,
            assistant: Allowed::default(),
            assistant_gcode: false,
            dashboard: None,
            authority: None,
        }
    }

    pub fn authorities(&self) -> Result<Authorities, AuthorityError> {
        self.authority
            .as_deref()
            .map_or_else(|| Ok(Authorities::default()), Authorities::kept)
    }

    pub fn at_home(&self) -> Option<&Address> {
        if self.is_outside {
            self.other.as_ref().map(|SavedAddress(address)| address)
        } else {
            Some(&self.address.0)
        }
    }

    pub fn outside(&self) -> Option<&Address> {
        if self.is_outside {
            Some(&self.address.0)
        } else {
            self.other.as_ref().map(|SavedAddress(address)| address)
        }
    }

    pub fn is_at(&self, address: &Address) -> bool {
        self.address.0 == *address
            || self
                .other
                .as_ref()
                .is_some_and(|SavedAddress(other)| other == address)
    }
}

impl Preferences {
    pub fn read(text: &str, path: &Path) -> Result<Self, DesktopError> {
        let not_understood = |source| DesktopError::SettingsNotUnderstood {
            path: path.to_owned(),
            source,
        };
        let Stamp { version } = toml::from_str(text).map_err(not_understood)?;

        if version > SUPPORTED {
            return Err(DesktopError::NewerSettings {
                path: path.to_owned(),
                found: version,
                supported: SUPPORTED,
            });
        }

        toml::from_str(text).map_err(not_understood)
    }

    pub fn write(&self) -> Result<String, DesktopError> {
        Ok(toml::to_string(&Stamped {
            version: SUPPORTED,
            preferences: self,
        })?)
    }

    pub fn printer_at(&self, address: &Address) -> Option<&SavedPrinter> {
        self.printers
            .iter()
            .find(|printer| printer.address.0 == *address)
    }

    pub fn printer_at_mut(&mut self, address: &Address) -> Option<&mut SavedPrinter> {
        self.printers
            .iter_mut()
            .find(|printer| printer.address.0 == *address)
    }

    pub fn shown_printer(&self) -> Option<&SavedPrinter> {
        self.shown
            .as_ref()
            .and_then(|SavedAddress(address)| self.printer_at(address))
            .or(self.printers.first())
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(flag: &bool) -> bool {
    !flag
}

fn is_usual<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn is_the_usual_look(look: &Look) -> bool {
    *look == Look::default()
}

fn page_of_a_slug<'de, D: Deserializer<'de>>(source: D) -> Result<Page, D::Error> {
    let slug = String::deserialize(source)?;

    Ok(Page::from_slug(&slug).unwrap_or_default())
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn slug_of_a_page<S: Serializer>(page: &Page, target: S) -> Result<S::Ok, S::Error> {
    target.serialize_str(page.slug())
}

#[cfg(test)]
mod tests {
    use tiller_client::{FileColumn, FilePath, ThemeChoice};
    use tiller_theme::{Colour, Theme, Token, default_theme};

    use super::*;

    const FIRST_VERSION: &str = r#"
version = 1
page = "bed-mesh"
shown = "https://prints.example:443/voron"

[window]
width = 1440.0
height = 900.0
is_maximised = true

[[printers]]
name = "Bench"
address = "bench.local:7125"

[[printers]]
name = "Voron"
address = "https://prints.example/voron"
"#;

    fn read(text: &str) -> Result<Preferences, DesktopError> {
        Preferences::read(text, Path::new("desktop.toml"))
    }

    #[test]
    fn a_file_of_the_first_version_is_read_whole_and_written_back_the_same() {
        let read_once = read(FIRST_VERSION).unwrap();
        let read_again = read(&read_once.write().unwrap()).unwrap();

        assert_eq!(read_once.page, Page::BedMesh);
        assert_eq!(read_once.shown_printer().unwrap().name, "Voron");
        assert!(read_once.window.unwrap().is_maximised);
        assert_eq!(read_again, read_once);
    }

    #[test]
    fn a_printer_remembers_that_it_has_a_key_but_a_first_version_has_none() {
        let mut preferences = read(FIRST_VERSION).unwrap();

        assert!(preferences.printers.iter().all(|printer| !printer.has_key));

        preferences.printers[1].has_key = true;

        let written = preferences.write().unwrap();

        assert_eq!(read(&written).unwrap(), preferences);
        assert_eq!(written.matches("has_key").count(), 1);
    }

    #[test]
    fn a_printer_keeps_both_its_addresses_and_which_of_them_is_the_one_outside() {
        let mut preferences = read(FIRST_VERSION).unwrap();

        let at_home = preferences.printers[0].clone();
        let tunnel: Address = "https://printer.example.com".parse().unwrap();

        assert_eq!(at_home.at_home(), Some(&at_home.address.0));
        assert_eq!(at_home.outside(), None);

        preferences.printers[0].other = Some(SavedAddress(tunnel.clone()));
        preferences.printers[0].likeness = Some(Likeness {
            hostname: Some("bench".to_owned()),
            hardware: ["d8:3a:dd:00:00:01".to_owned()].into(),
            public_key: Some("the public key".to_owned()),
            needs_no_key: true,
        });
        preferences.printers[1] = SavedPrinter {
            is_outside: true,
            ..SavedPrinter::new("Voron".to_owned(), tunnel.clone())
        };

        let read_again = read(&preferences.write().unwrap()).unwrap();

        assert_eq!(read_again, preferences);
        assert_eq!(read_again.printers[0].outside(), Some(&tunnel));
        assert_eq!(read_again.printers[1].outside(), Some(&tunnel));
        assert_eq!(read_again.printers[1].at_home(), None);
    }

    #[test]
    fn older_files_let_no_assistant_in_and_what_is_allowed_is_kept_for_each_printer() {
        let mut preferences = read(&FIRST_VERSION.replace("version = 1", "version = 3")).unwrap();

        assert!(!preferences.assistant);
        assert!(
            preferences.printers.iter().all(|printer| {
                printer.assistant == Allowed::Reading && !printer.assistant_gcode
            })
        );

        preferences.assistant = true;
        preferences.printers[0].assistant = Allowed::Nothing;
        preferences.printers[1].assistant = Allowed::Asking;
        preferences.printers[1].assistant_gcode = true;

        assert_eq!(read(&preferences.write().unwrap()).unwrap(), preferences);
    }

    #[test]
    fn a_file_of_the_fourth_version_shows_files_as_usual_and_a_choice_of_columns_is_kept() {
        let mut preferences = read(&FIRST_VERSION.replace("version = 1", "version = 4")).unwrap();

        assert_eq!(preferences.files, FileLayout::default());
        assert!(!preferences.write().unwrap().contains("[files]"));

        preferences.files.show(FileColumn::Size, false);
        preferences
            .files
            .sort_by(&FilePath::gcodes(), Some(FileColumn::Time));
        preferences.files.shows_hidden = true;

        let written = preferences.write().unwrap();

        assert!(written.starts_with("version = 12\n"));
        assert_eq!(read(&written).unwrap(), preferences);
    }

    #[test]
    fn a_file_of_the_fifth_version_shows_the_printers_theme_and_a_theme_of_its_own_is_kept_whole() {
        let mut preferences = read(&FIRST_VERSION.replace("version = 1", "version = 5")).unwrap();

        assert_eq!(preferences.look, Look::default());
        assert!(!preferences.write().unwrap().contains("[look"));

        let mut nord = Theme {
            name: "Nord".to_owned(),
            ..default_theme()
        };

        nord.palette.paint(Token::Accent, Colour::hex(0x0088_c0d0));
        preferences.look.choose(ThemeChoice::One, true);
        preferences.look.pick("nord", &nord);

        let read_again = read(&preferences.write().unwrap()).unwrap();

        assert_eq!(read_again, preferences);
        assert_eq!(read_again.look.theme(true), nord);
    }

    #[test]
    fn a_file_of_the_sixth_version_knows_no_uuid_and_one_learned_is_kept() {
        let mut preferences = read(&FIRST_VERSION.replace("version = 1", "version = 6")).unwrap();

        assert!(
            preferences
                .printers
                .iter()
                .all(|printer| { printer.uuid.is_none() && printer.declined_move.is_none() })
        );

        preferences.printers[0].uuid = Some("4f2a".to_owned());
        preferences.printers[0].declined_move = Some(SavedAddress("192.168.1.40".parse().unwrap()));

        assert_eq!(read(&preferences.write().unwrap()).unwrap(), preferences);
    }

    #[test]
    fn a_file_of_the_eighth_version_is_read_whole_and_a_dashboard_learned_is_kept() {
        let eighth = FIRST_VERSION.replace("version = 1", "version = 8");
        let mut preferences = read(&eighth).unwrap();

        assert_eq!(preferences, read(FIRST_VERSION).unwrap());
        assert!(
            preferences
                .printers
                .iter()
                .all(|printer| printer.dashboard.is_none())
        );

        preferences.printers[0].dashboard =
            Some(r#"{"columns":[["moves"],["print"]],"of_tomorrow":null}"#.to_owned());

        let written = preferences.write().unwrap();

        assert!(written.starts_with("version = 12\n"));
        assert_eq!(read(&written).unwrap(), preferences);
    }

    #[test]
    fn a_file_of_the_ninth_version_knows_no_authority_and_one_added_is_kept() {
        let ninth = FIRST_VERSION.replace("version = 1", "version = 9");
        let mut preferences = read(&ninth).unwrap();

        assert_eq!(preferences, read(FIRST_VERSION).unwrap());
        assert!(
            preferences
                .printers
                .iter()
                .all(|printer| { printer.authorities() == Ok(Authorities::default()) })
        );

        preferences.printers[0].authority =
            Some("-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_owned());

        let written = preferences.write().unwrap();

        assert!(written.starts_with("version = 12\n"));
        assert_eq!(read(&written).unwrap(), preferences);
    }

    #[test]
    fn a_file_of_the_tenth_version_tells_everything_and_what_is_switched_off_is_kept() {
        let tenth = FIRST_VERSION.replace("version = 1", "version = 10");

        let mut preferences = read(&tenth).unwrap();

        assert_eq!(preferences.background, Background::default());
        assert!(!preferences.write().unwrap().contains("background"));

        preferences.background.tell(TidingKind::Paused, false);
        preferences.background.stays_in_the_tray = false;

        let written = preferences.write().unwrap();

        assert_eq!(read(&written).unwrap(), preferences);
        assert!(written.starts_with("version = 12\n"));
        assert!(!preferences.background.is_told(TidingKind::Paused));
        assert!(preferences.background.is_told(TidingKind::Failed));
    }

    #[test]
    fn a_file_of_the_eleventh_version_shows_scrollbars_stops_at_once_and_keeps_other_choices() {
        let eleventh = FIRST_VERSION.replace("version = 1", "version = 11");
        let mut preferences = read(&eleventh).unwrap();

        assert_eq!(preferences.scrollbars, Scrollbars::On);
        assert_eq!(preferences.emergency_stop, StopPress::OneClick);
        assert!(!preferences.write().unwrap().contains("scrollbars"));
        assert!(!preferences.write().unwrap().contains("emergency_stop"));

        for scrollbars in Scrollbars::ALL {
            for press in StopPress::ALL {
                preferences.scrollbars = scrollbars;
                preferences.emergency_stop = press;

                assert_eq!(read(&preferences.write().unwrap()).unwrap(), preferences);
            }
        }
    }

    #[test]
    fn what_is_missing_or_unknown_falls_back_without_losing_the_printers() {
        let sparse = read(
            "version = 1\npage = \"telescope\"\n[[printers]]\nname = \"A\"\naddress = \"a.local\"\n",
        )
        .unwrap();

        assert_eq!(sparse.page, Page::Dashboard);
        assert_eq!(sparse.shown_printer().unwrap().name, "A");
    }

    #[test]
    fn a_newer_file_and_one_that_is_not_ours_are_told_apart() {
        assert!(matches!(
            read("version = 13\n[[printers]]\nname = 4\n"),
            Err(DesktopError::NewerSettings {
                found: 13,
                supported: 12,
                ..
            })
        ));

        for text in [
            "",
            "page = \"files\"",
            "version = 1\nprinters = 3",
            "version = 1\n[[printers]]\nname = \"A\"\naddress = \"a b\"",
        ] {
            assert!(
                matches!(read(text), Err(DesktopError::SettingsNotUnderstood { .. })),
                "{text:?}"
            );
        }
    }
}
