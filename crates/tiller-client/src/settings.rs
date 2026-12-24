mod checks;
mod deed;
mod kept;
mod look;
mod offered_preset;
mod preset;
mod preset_form;
mod reason;
mod shown_themes;
mod theme;
mod theme_form;
mod unit_choice;

pub use tiller_gcode::check::Check;
use tiller_gcode::check::Tests;
use tiller_theme::{Theme, built_in, default_theme};

pub use self::{
    checks::{CheckRow, OwnTestForm, OwnTestKind, OwnTestRow},
    deed::SettingsDeed,
    look::{Look, ThemeChoice},
    offered_preset::OfferedPreset,
    preset::{Preset, PresetRow},
    preset_form::PresetForm,
    reason::SettingsReason,
    shown_themes::{ShownThemes, ThemeDeed, ThemeRow},
    theme::{file_name_of_a_theme, take_in_a_theme},
    theme_form::ThemeForm,
    unit_choice::UnitChoice,
};
pub(crate) use self::{
    kept::KeptSettings,
    offered_preset::{Elsewhere, OtherApp},
};
use crate::{Units, dashboard::DashboardLayout, kept::KeptReading};

const LONGEST_NAME: usize = 40;
const MOST_ALIKE: u32 = 1000;

#[derive(Debug, Default)]
pub struct Settings {
    pub(crate) reading: KeptReading<KeptSettings>,
    pub(crate) elsewhere: Elsewhere,
    as_last_seen: KeptSettings,
}

impl Settings {
    pub(crate) fn before_reading(dashboard_as_seen: Option<&str>) -> Self {
        Self {
            as_last_seen: dashboard_as_seen.map_or_default(KeptSettings::of_a_dashboard_as_seen),
            ..Self::default()
        }
    }

    pub fn dashboard_as_seen(&self) -> Option<String> {
        self.kept_or_as_last_seen().dashboard_if_laid_out()
    }

    pub fn is_known(&self) -> bool {
        self.reading.kept().is_some()
    }

    pub fn problem(&self) -> Option<&str> {
        self.reading.problem()
    }

    pub fn theme_for_all(&self) -> Theme {
        self.kept()
            .and_then(|kept| self.theme(kept.theme_for_all()?))
            .unwrap_or_else(default_theme)
    }

    pub fn theme(&self, id: &str) -> Option<Theme> {
        built_in(id).or_else(|| self.kept()?.themes().get(id).cloned())
    }

    pub fn tests(&self) -> Tests {
        self.kept()
            .map_or_else(Tests::default, |kept| kept.tests().clone())
    }

    pub(crate) fn kept(&self) -> Option<&KeptSettings> {
        self.reading.kept()
    }

    pub(crate) fn units(&self) -> Units {
        self.kept().map_or_default(KeptSettings::units)
    }

    pub(crate) fn dashboard(&self) -> DashboardLayout {
        self.kept_or_as_last_seen().dashboard().clone()
    }

    fn kept_or_as_last_seen(&self) -> &KeptSettings {
        self.kept().unwrap_or(&self.as_last_seen)
    }

    pub(crate) fn lost(&mut self) {
        self.reading.lost();
        self.elsewhere.lost();
    }
}

fn id_of(name: &str) -> String {
    name.to_lowercase()
}

fn first_free(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(name) {
        return name.to_owned();
    }

    (2..MOST_ALIKE)
        .map(|number| format!("{name} {number}"))
        .find(|numbered| !is_taken(numbered))
        .unwrap_or_else(|| name.to_owned())
}
