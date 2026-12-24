use tiller_client::ThemeForm;
use tiller_theme::Token;

use super::ShownToken;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterThemeText {
    Name,
    Colour { token: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownThemeColour {
    pub slot: PrinterThemeText,
    pub label: String,
    pub colour: String,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownThemeGroup {
    pub title: String,
    pub colours: Vec<ShownThemeColour>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownThemeForm {
    pub title: String,
    pub about: String,
    pub name_label: String,
    pub scheme_label: String,
    pub schemes: Vec<String>,
    pub scheme: u32,
    pub groups: Vec<ShownThemeGroup>,
    pub preview: Vec<ShownToken>,
    pub faint: Option<String>,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

impl ShownThemeForm {
    pub(crate) fn of(
        form: &ThemeForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let colour = |token: &Token| {
            let slot = Token::ALL
                .iter()
                .position(|known| known == token)
                .unwrap_or_default();

            ShownThemeColour {
                slot: PrinterThemeText::Colour {
                    token: u32::try_from(slot).unwrap_or(u32::MAX),
                },
                label: ThemeForm::label(*token),
                colour: form.colour(*token).to_string(),
                problem: form.colour_problem(*token).map(str::to_owned),
            }
        };
        let groups = ThemeForm::GROUPS
            .iter()
            .map(|(title, tokens)| ShownThemeGroup {
                title: (*title).to_owned(),
                colours: tokens.iter().map(colour).collect(),
            })
            .collect();
        let scheme = ThemeForm::SCHEMES
            .iter()
            .position(|(scheme, _)| *scheme == form.scheme())
            .unwrap_or_default();

        Self {
            title: form.title().to_owned(),
            about: ThemeForm::ABOUT.to_owned(),
            name_label: ThemeForm::NAME.to_owned(),
            scheme_label: ThemeForm::SCHEME.to_owned(),
            schemes: ThemeForm::SCHEMES.map(|(_, name)| name.to_owned()).to_vec(),
            scheme: u32::try_from(scheme).unwrap_or(u32::MAX),
            groups,
            preview: ShownToken::all_of(&form.preview().palette),
            faint: form.faint(),
            save_label: ThemeForm::SAVE.to_owned(),
            back_label: ThemeForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}
