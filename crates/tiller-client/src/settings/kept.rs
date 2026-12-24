use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tiller_gcode::check::{OwnTest, Tests};
use tiller_theme::{Theme, built_in};

use super::{Preset, checks::id_of_a_test, id_of, theme};
use crate::{
    Units,
    dashboard::{DASHBOARD, DashboardLayout},
    kept::{Drawer, Write},
};

const THEME: &str = "theme";
const THEMES: &str = "themes";
const PRESETS: &str = "presets";
const UNITS: &str = "units";
const PALETTE: &str = "palette";

pub(super) const TEMPERATURE: &str = "temperature";
pub(super) const CLOCK: &str = "clock";
pub(super) const WEEK: &str = "week";

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct KeptSettings {
    raw: Value,
    theme: Option<String>,
    themes: BTreeMap<String, Theme>,
    presets: BTreeMap<String, Preset>,
    units: Units,
    dashboard: DashboardLayout,
    tests: Tests,
}

impl KeptSettings {
    pub fn read(raw: Value) -> Self {
        let units = &raw[UNITS];

        Self {
            theme: raw[THEME].as_str().map(ToOwned::to_owned),
            themes: every(&raw[THEMES], |_, value| theme::kept(value)),
            presets: every(&raw[PRESETS], Preset::kept),
            units: Units {
                degrees: known(&units[TEMPERATURE]),
                clock: known(&units[CLOCK]),
                week: known(&units[WEEK]),
            },
            dashboard: DashboardLayout::read(&raw[DASHBOARD]),
            tests: Tests::kept(&raw[Tests::KEY]),
            raw,
        }
    }

    pub fn of_a_dashboard_as_seen(text: &str) -> Self {
        serde_json::from_str::<Value>(text)
            .map_or_default(|dashboard| Self::read(json!({ DASHBOARD: dashboard })))
    }

    pub fn dashboard_if_laid_out(&self) -> Option<String> {
        (self.dashboard != DashboardLayout::default()).then(|| self.raw[DASHBOARD].to_string())
    }

    pub fn after(&self, write: &Write) -> Self {
        let mut raw = self.raw.clone();

        write.carry_out(&mut raw);
        Self::read(raw)
    }

    pub fn theme_for_all(&self) -> Option<&str> {
        self.theme.as_deref()
    }

    pub fn themes(&self) -> &BTreeMap<String, Theme> {
        &self.themes
    }

    pub fn presets(&self) -> &BTreeMap<String, Preset> {
        &self.presets
    }

    pub fn units(&self) -> Units {
        self.units
    }

    pub fn dashboard(&self) -> &DashboardLayout {
        &self.dashboard
    }

    pub fn tests(&self) -> &Tests {
        &self.tests
    }

    pub(super) fn has_a_theme_at(&self, id: &str) -> bool {
        built_in(id).is_some() || self.raw[THEMES].get(id).is_some()
    }

    pub(super) fn has_a_preset_at(&self, id: &str) -> bool {
        self.raw[PRESETS].get(id).is_some()
    }

    pub(super) fn name_of_a_theme_is_taken(
        &self,
        name: &str,
        by_another_than: Option<&str>,
    ) -> bool {
        let is_another = |id: &str| by_another_than != Some(id);
        let id = id_of(name);

        built_in(&id).is_some()
            || self.has_a_theme_at(&id) && is_another(&id)
            || self
                .themes
                .iter()
                .any(|(other, theme)| is_another(other) && id_of(&theme.name) == id)
    }

    pub(super) fn name_of_a_preset_is_taken(
        &self,
        name: &str,
        by_another_than: Option<&str>,
    ) -> bool {
        let is_another = |id: &str| by_another_than != Some(id);
        let id = id_of(name);

        self.has_a_preset_at(&id) && is_another(&id)
            || self
                .presets
                .iter()
                .any(|(other, preset)| is_another(other) && id_of(&preset.name) == id)
    }

    pub(super) fn put_theme(&self, id: &str, theme: &Theme) -> Write {
        let written = json!(theme);
        let kept = &self.raw[THEMES][id];

        let mut value = laid_over(kept, &written);

        value[PALETTE] = laid_over(&kept[PALETTE], &written[PALETTE]);

        Drawer::Settings.put(&[THEMES, id], value)
    }

    pub(super) fn remove_theme(&self, id: &str) -> Vec<Write> {
        let is_for_all = self.theme_for_all() == Some(id);
        let drawer = Drawer::Settings;

        [drawer.clear(&[THEMES, id])]
            .into_iter()
            .chain(is_for_all.then(|| drawer.clear(&[THEME])))
            .collect()
    }

    pub(super) fn put_theme_for_all(id: &str) -> Write {
        Drawer::Settings.put(&[THEME], json!(id))
    }

    pub(super) fn put_preset(&self, id: &str, preset: &Preset) -> Write {
        let value = laid_over(&self.raw[PRESETS][id], &json!(preset));

        Drawer::Settings.put(&[PRESETS, id], value)
    }

    pub(super) fn remove_preset(id: &str) -> Write {
        Drawer::Settings.clear(&[PRESETS, id])
    }

    pub(super) fn put_unit(name: &str, value: Value) -> Write {
        Drawer::Settings.put(&[UNITS, name], value)
    }

    pub(super) fn switch_off(check: &str) -> Write {
        Drawer::Settings.put(&[Tests::KEY, Tests::SWITCHED_OFF, check], json!(true))
    }

    pub(super) fn switch_on(check: &str) -> Write {
        Drawer::Settings.clear(&[Tests::KEY, Tests::SWITCHED_OFF, check])
    }

    pub(super) fn put_test(test: &OwnTest) -> Write {
        Drawer::Settings.put(&[Tests::KEY, Tests::OWN, &id_of_a_test(test)], json!(test))
    }

    pub(super) fn remove_test(test: &OwnTest) -> Write {
        Drawer::Settings.clear(&[Tests::KEY, Tests::OWN, &id_of_a_test(test)])
    }
}

fn every<T>(value: &Value, read: impl Fn(&str, &Value) -> Option<T>) -> BTreeMap<String, T> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(id, _)| !id.is_empty())
        .filter_map(|(id, value)| Some((id.clone(), read(id, value)?)))
        .collect()
}

fn known<T: Default + DeserializeOwned>(value: &Value) -> T {
    T::deserialize(value).unwrap_or_default()
}

fn laid_over(kept: &Value, written: &Value) -> Value {
    let fields = |value: &Value| value.as_object().cloned().unwrap_or_default();
    let mut whole = fields(kept);

    whole.extend(fields(written));
    Value::Object(whole)
}
