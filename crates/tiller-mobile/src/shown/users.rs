use tiller_client::{SigningIn, UserForm, UserReason, UsersCard};

use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUsers {
    pub title: String,
    pub empty: Option<String>,
    pub rows: Vec<ShownUser>,
    pub problem: Option<String>,
    pub add: ShownEntry,
    pub change_password: ShownEntry,
    pub unprotected: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUser {
    pub name: String,
    pub title: String,
    pub created: Option<String>,
    pub remove: ShownButton,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownEntry {
    pub label: String,
    pub refused: Option<String>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterUserForm {
    Add,
    Password,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterUserText {
    First,
    New,
    Again,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownUserForm {
    pub title: String,
    pub first_label: String,
    pub first_is_secret: bool,
    pub new_label: String,
    pub again_label: String,
    pub stays: Option<String>,
    pub unprotected: Option<String>,
    pub save_label: String,
    pub back_label: String,
    pub problem: Option<String>,
    pub is_waiting: bool,
    pub is_kept: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownApiKey {
    pub toggle_label: String,
    pub is_visible: bool,
    pub is_waiting: bool,
    pub copy_label: String,
    pub copied_label: String,
    pub not_copied_label: String,
    pub renew: ShownButton,
}

impl From<PrinterUserForm> for UserForm {
    fn from(form: PrinterUserForm) -> Self {
        match form {
            PrinterUserForm::Add => Self::Add,
            PrinterUserForm::Password => Self::Password,
        }
    }
}

impl ShownUsers {
    pub(crate) fn of(view: &View, is_protected_on_the_way: bool) -> Option<Self> {
        let card = UsersCard::of(view.session, view.seconds_east())?;
        let busy = card
            .changing
            .then(|| UserReason::Changing.words().to_owned());

        Some(Self {
            title: UsersCard::TITLE.to_owned(),
            empty: card.rows.is_empty().then(|| UsersCard::EMPTY.to_owned()),
            rows: card
                .rows
                .into_iter()
                .map(|row| ShownUser {
                    remove: view.labelled(UsersCard::REMOVE, UsersCard::remove(&row.name)),
                    name: row.name,
                    title: row.title,
                    created: row.created,
                })
                .collect(),
            problem: card.problem,
            add: ShownEntry {
                label: UserForm::Add.label().to_owned(),
                refused: busy.clone(),
            },
            change_password: ShownEntry {
                label: UserForm::Password.label().to_owned(),
                refused: card.password.err().map(str::to_owned).or(busy),
            },
            unprotected: unprotected(is_protected_on_the_way),
        })
    }
}

impl ShownUserForm {
    pub(crate) fn of(
        form: UserForm,
        is_protected_on_the_way: bool,
        problem: Option<String>,
        is_waiting: bool,
        is_kept: bool,
    ) -> Self {
        let is_password = form == UserForm::Password;

        Self {
            title: form.label().to_owned(),
            first_label: form.first().to_owned(),
            first_is_secret: is_password,
            new_label: UserForm::NEW.to_owned(),
            again_label: UserForm::AGAIN.to_owned(),
            stays: is_password.then(|| UserForm::STAYS.to_owned()),
            unprotected: unprotected(is_protected_on_the_way),
            save_label: form.label().to_owned(),
            back_label: UserForm::BACK.to_owned(),
            problem,
            is_waiting,
            is_kept,
        }
    }
}

impl ShownApiKey {
    pub(crate) fn of(view: &View, is_visible: bool, is_waiting: bool) -> Self {
        let toggle = if is_visible {
            UsersCard::HIDE
        } else {
            UsersCard::SHOW
        };

        Self {
            toggle_label: toggle.to_owned(),
            is_visible,
            is_waiting,
            copy_label: UsersCard::COPY.to_owned(),
            copied_label: UsersCard::COPIED.to_owned(),
            not_copied_label: UsersCard::COPY_FAILED.to_owned(),
            renew: view.labelled(UsersCard::RENEW, UsersCard::renew()),
        }
    }
}

fn unprotected(is_protected_on_the_way: bool) -> Option<String> {
    (!is_protected_on_the_way).then(|| SigningIn::UNPROTECTED.to_owned())
}
