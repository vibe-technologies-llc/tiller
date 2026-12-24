use tiller_gcode::check::{Check, OwnTest};
use tiller_theme::Theme;

use super::{
    Preset, SettingsReason, UnitChoice, checks::switch, first_free, id_of, kept::KeptSettings,
};
use crate::{Action, DashboardDeed, Effect, Offer, Question, Reason, Session, kept::Write};

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsDeed {
    KeepTheme { id: Option<String>, theme: Theme },
    DeleteTheme { id: String, name: String },
    ThemeForAll { id: String, name: String },
    KeepPreset { id: Option<String>, preset: Preset },
    DeletePreset { id: String, name: String },
    TakeOver(Vec<Preset>),
    Measure(UnitChoice),
    Arrange(DashboardDeed),
    SwitchCheck { check: Check, on: bool },
    KeepTest(OwnTest),
    DeleteTest(OwnTest),
}

impl SettingsDeed {
    pub fn action(self) -> Action {
        Action::Settings(self)
    }

    pub fn label(&self) -> String {
        match self {
            Self::KeepTheme { theme, .. } => format!("The theme {}", theme.name),
            Self::DeleteTheme { name, .. } => format!("Delete the theme {name}"),
            Self::ThemeForAll { name, .. } => format!("{name} for every app"),
            Self::KeepPreset { preset, .. } => format!("The preset {}", preset.name),
            Self::DeletePreset { name, .. } => format!("Delete the preset {name}"),
            Self::TakeOver(presets) if presets.len() == 1 => "Take it over".to_owned(),
            Self::TakeOver(_) => "Take them over".to_owned(),
            Self::Measure(choice) => choice.label().to_owned(),
            Self::Arrange(deed) => deed.label(),
            Self::SwitchCheck { check, on: true } => format!("Check {}", check.title()),
            Self::SwitchCheck { check, on: false } => format!("Do not check {}", check.title()),
            Self::KeepTest(test) => format!("The test {}", test.title()),
            Self::DeleteTest(test) => format!("Delete the test {}", test.title()),
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.writes(session), self.question()) {
            (Err(reason), _) => Offer::Refused(reason),
            (Ok(_), Some(question)) => Offer::Ask(question),
            (Ok(_), None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        self.writes(session)?;

        let (title, words) = self.question().map_or_else(
            || (format!("{}?", self.label()), String::new()),
            |question| (question.title, question.consequence),
        );

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    pub(crate) fn writes(&self, session: &Session) -> Result<Vec<Write>, Reason> {
        let kept = session.settings_to_change()?;

        Ok(match self {
            Self::KeepTheme { id, theme } => vec![keep_theme(kept, id.as_deref(), theme)?],

            Self::DeleteTheme { id, name } => {
                if !kept.themes().contains_key(id) {
                    return Err(Reason::NoSuchFile(name.clone()));
                }

                kept.remove_theme(id)
            }

            Self::ThemeForAll { id, name } => {
                if session.settings().theme(id).is_none() {
                    return Err(Reason::NoSuchFile(name.clone()));
                }

                vec![KeptSettings::put_theme_for_all(id)]
            }

            Self::KeepPreset { id, preset } => vec![keep_preset(kept, id.as_deref(), preset)?],

            Self::DeletePreset { id, name } => {
                if !kept.presets().contains_key(id) {
                    return Err(Reason::NoSuchFile(name.clone()));
                }

                vec![KeptSettings::remove_preset(id)]
            }

            Self::TakeOver(presets) => take_over(kept, presets)?,
            Self::Measure(choice) => vec![choice.write()],
            Self::Arrange(deed) => vec![deed.write(kept.dashboard())?],
            Self::SwitchCheck { check, on } => switch(*check, *on).into_iter().collect(),
            Self::KeepTest(test) => vec![KeptSettings::put_test(test)],

            Self::DeleteTest(test) => {
                if !kept.tests().own.contains(test) {
                    return Err(Reason::NoSuchFile(test.title()));
                }

                vec![KeptSettings::remove_test(test)]
            }
        })
    }

    fn question(&self) -> Option<Question> {
        let (title, consequence) = match self {
            Self::DeleteTheme { name, .. } => (
                format!("Delete the theme {name}?"),
                "It is gone from every app. One that shows it keeps showing it until another is \
                 picked there.",
            ),

            Self::DeletePreset { name, .. } => (
                format!("Delete the preset {name}?"),
                "It is gone from every app. The heaters stay as they are.",
            ),

            _ => return None,
        };

        Some(Question {
            title,
            consequence: consequence.to_owned(),
            yes: "Delete".to_owned(),
            no: "Keep it".to_owned(),
            is_provisional: false,
        })
    }
}

fn keep_theme(kept: &KeptSettings, id: Option<&str>, theme: &Theme) -> Result<Write, Reason> {
    if theme.name.is_empty() {
        return Err(Reason::UnfitName(String::new()));
    }

    if !theme.palette.shows_the_stop() {
        return Err(SettingsReason::HidesTheStop.into());
    }

    if kept.name_of_a_theme_is_taken(&theme.name, id) {
        return Err(Reason::NameTaken(theme.name.clone()));
    }

    let id = id.map_or_else(|| id_of(&theme.name), ToOwned::to_owned);

    Ok(kept.put_theme(&id, theme))
}

fn keep_preset(kept: &KeptSettings, id: Option<&str>, preset: &Preset) -> Result<Write, Reason> {
    if preset.name.is_empty() {
        return Err(Reason::UnfitName(String::new()));
    }

    if preset.targets.is_empty() {
        return Err(SettingsReason::NoHeater.into());
    }

    if kept.name_of_a_preset_is_taken(&preset.name, id) {
        return Err(Reason::NameTaken(preset.name.clone()));
    }

    let id = id.map_or_else(|| id_of(&preset.name), ToOwned::to_owned);

    Ok(kept.put_preset(&id, preset))
}

fn take_over(kept: &KeptSettings, presets: &[Preset]) -> Result<Vec<Write>, Reason> {
    if presets.is_empty() {
        return Err(Reason::NothingChosen);
    }

    let mut taken: Vec<String> = Vec::new();

    Ok(presets
        .iter()
        .map(|preset| {
            let name = first_free(&preset.name, |name| {
                taken.contains(&id_of(name)) || kept.name_of_a_preset_is_taken(name, None)
            });
            let id = id_of(&name);

            taken.push(id.clone());

            kept.put_preset(
                &id,
                &Preset {
                    name,
                    targets: preset.targets.clone(),
                },
            )
        })
        .collect())
}
