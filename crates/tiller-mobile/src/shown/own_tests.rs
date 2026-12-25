use tiller_client::{OwnTestForm, OwnTestKind, OwnTestRow};

use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOwnTests {
    pub title: String,
    pub none_words: Option<String>,
    pub rows: Vec<ShownOwnTest>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOwnTest {
    pub title: String,
    pub delete: ShownButton,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownOwnTestForm {
    pub title: String,
    pub kind_label: String,
    pub kinds: Vec<String>,
    pub kind: u32,
    pub unit: String,
    pub example: String,
    pub save_label: String,
    pub back_label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

impl ShownOwnTests {
    pub(crate) fn of(view: &View) -> Self {
        let rows = OwnTestRow::all(view.session);

        Self {
            title: OwnTestRow::TITLE.to_owned(),
            none_words: rows.is_empty().then(|| OwnTestRow::NONE.to_owned()),
            rows: rows
                .into_iter()
                .map(|row| ShownOwnTest {
                    title: row.title,
                    delete: view.button(row.deletion),
                })
                .collect(),
        }
    }
}

impl ShownOwnTestForm {
    pub(crate) fn of(
        form: &OwnTestForm,
        refused: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let kind = form.kind();
        let chosen = OwnTestKind::ALL.iter().position(|one| *one == kind);

        Self {
            title: OwnTestForm::NEW.to_owned(),
            kind_label: OwnTestForm::KIND.to_owned(),
            kinds: OwnTestKind::ALL.map(|one| one.label().to_owned()).into(),
            kind: chosen.map_or(0, super::common::counted),
            unit: kind.unit().to_owned(),
            example: kind.example().to_owned(),
            save_label: OwnTestForm::SAVE.to_owned(),
            back_label: OwnTestForm::BACK.to_owned(),
            refused,
            is_waiting,
            is_kept,
        }
    }
}
