use tiller_client::{
    CheckRow, Clock, Degrees, FirstDay, Look, OwnTestForm, Preset, PresetForm, PresetRow,
    SettingsDeed, ShownThemes, ThemeDeed, ThemeRow, UnitChoice,
};
use tiller_theme::Palette;

use super::{ShownEntry, ShownOfferedPresets, ShownOwnTests};
use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownSettings {
    pub refused: Option<String>,
    pub themes: Vec<ShownTheme>,
    pub presets: Vec<ShownPreset>,
    pub new_preset: ShownEntry,
    pub no_preset_words: Option<String>,
    pub offered: ShownOfferedPresets,
    pub units: Vec<ShownUnit>,
    pub checks: Vec<ShownCheckSwitch>,
    pub own_tests: ShownOwnTests,
    pub new_test: ShownEntry,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTheme {
    pub id: String,
    pub name: String,
    pub words: String,
    pub is_picked: bool,
    pub tokens: Vec<ShownToken>,
    pub pick: ShownButton,
    pub copy_label: String,
    pub change_label: Option<String>,
    pub delete: Option<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownToken {
    pub name: String,
    pub colour: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPreset {
    pub id: String,
    pub name: String,
    pub change_label: String,
    pub words: String,
    pub spoken: String,
    pub heat: ShownButton,
    pub delete: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUnit {
    pub label: String,
    pub choices: Vec<ShownUnitChoice>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUnitChoice {
    pub label: String,
    pub is_on: bool,
    pub choose: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCheckSwitch {
    pub title: String,
    pub about: String,
    pub is_on: bool,
    pub switch: ShownButton,
}

impl ShownSettings {
    pub(crate) fn of(view: &View) -> Self {
        let session = view.session;
        let themes = ShownThemes::of(Some(session), &Look::default(), false);
        let presets = PresetRow::all(session);

        let no_preset_words = presets.is_empty().then(|| Preset::words_for_none(session));

        Self {
            refused: session
                .refuses_new_settings()
                .map(|reason| reason.to_string()),
            themes: themes
                .rows
                .into_iter()
                .map(|row| ShownTheme::of(view, row))
                .collect(),
            presets: presets
                .into_iter()
                .map(|row| ShownPreset {
                    change_label: row.change_words(),
                    id: row.id,
                    name: row.name,
                    words: row.words,
                    spoken: row.spoken,
                    heat: view.button(row.press),
                    delete: view.button(row.deletion),
                })
                .collect(),
            new_preset: ShownEntry {
                label: PresetForm::NEW.to_owned(),
                refused: PresetForm::why_not(session),
            },
            no_preset_words,
            offered: ShownOfferedPresets::of(view),
            units: units(view),
            checks: CheckRow::all(session)
                .into_iter()
                .map(|row| ShownCheckSwitch {
                    title: row.title.to_owned(),
                    about: row.about.to_owned(),
                    is_on: row.is_on,
                    switch: view.button(row.press),
                })
                .collect(),
            own_tests: ShownOwnTests::of(view),
            new_test: ShownEntry {
                label: OwnTestForm::NEW.to_owned(),
                refused: session
                    .refuses_new_settings()
                    .map(|reason| reason.to_string()),
            },
        }
    }
}

impl ShownTheme {
    fn of(view: &View, row: ThemeRow) -> Self {
        let pick = view.button(
            SettingsDeed::ThemeForAll {
                id: row.id.clone(),
                name: row.name.clone(),
            }
            .action(),
        );

        Self {
            pick,
            copy_label: ThemeDeed::Copy.label().to_owned(),
            change_label: row.is_kept().then(|| ThemeDeed::Change.label().to_owned()),
            delete: row.deletion.map(|action| view.button(action)),
            tokens: ShownToken::all_of(&row.theme.palette),
            id: row.id,
            name: row.name,
            words: row.words,
            is_picked: row.is_picked,
        }
    }
}

impl ShownToken {
    pub(crate) fn all_of(palette: &Palette) -> Vec<Self> {
        palette
            .tokens()
            .map(|(name, colour)| Self {
                name: name.to_owned(),
                colour: colour.to_string(),
            })
            .into()
    }
}

fn units(view: &View) -> Vec<ShownUnit> {
    let kept = view.session.units();
    let group = |label: &str, choices: Vec<(&str, bool, UnitChoice)>| ShownUnit {
        label: label.to_owned(),
        choices: choices
            .into_iter()
            .map(|(label, is_on, choice)| ShownUnitChoice {
                label: label.to_owned(),
                is_on,
                choose: view.button(SettingsDeed::Measure(choice).action()),
            })
            .collect(),
    };

    vec![
        group(
            UnitChoice::DEGREES,
            Degrees::ALL
                .map(|one| (one.label(), kept.degrees == one, UnitChoice::Degrees(one)))
                .into(),
        ),
        group(
            UnitChoice::CLOCK,
            Clock::ALL
                .map(|one| (one.label(), kept.clock == one, UnitChoice::Clock(one)))
                .into(),
        ),
        group(
            UnitChoice::WEEK,
            FirstDay::ALL
                .map(|one| (one.label(), kept.week == one, UnitChoice::Week(one)))
                .into(),
        ),
    ]
}
