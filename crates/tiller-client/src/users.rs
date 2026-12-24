use std::{
    fmt,
    sync::{Arc, OnceLock, Weak},
    time::Duration,
};

use tiller_protocol::{
    Secret,
    calls::access::{UserInfo, Users},
};

use crate::{
    Action, Credential, Effect, Offer, Question, Reason, Session, SigningIn,
    action::server_listens, calendar::date_and_time, kept::KeptReading,
};

#[derive(Default)]
pub(crate) struct Accounts {
    pub who: Option<UserInfo>,
    pub list: KeptReading<Users>,
    pub changing: bool,
    pub key_revision: u64,
    pub unavailable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsersCard {
    pub rows: Vec<UserRow>,
    pub password: Result<(), &'static str>,
    pub problem: Option<String>,
    pub changing: bool,
    pub key_revision: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserRow {
    pub name: String,
    pub title: String,
    pub created: Option<String>,
    pub refusal: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserForm {
    Add,
    Password,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserDeed(pub(crate) Work);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    Read,
    Add { name: String, password: Secret },
    Password { old: Secret, new: Secret },
    Remove(String),
    Show(ShownKey),
    Renew,
}

#[derive(Clone, Debug, Default)]
pub struct ShownKey(Arc<OnceLock<Secret>>);

impl PartialEq for ShownKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ShownKey {}

impl ShownKey {
    pub fn show(&self) -> Action {
        UserDeed(Work::Show(self.clone())).into()
    }

    pub fn revealed(&self) -> Option<&str> {
        self.0.get().map(Secret::reveal)
    }

    pub(crate) fn while_open(&self) -> Weak<OnceLock<Secret>> {
        Arc::downgrade(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserReason {
    NotServed,
    NotSignedIn,
    Yourself,
    Gone,
    Changing,
    NameMissing,
    OldMissing,
    PasswordMissing,
    RepeatMissing,
    Different,
}

impl UserReason {
    pub fn words(self) -> &'static str {
        match self {
            Self::NotServed => "This server does not manage users.",
            Self::NotSignedIn => "Sign in as a local user to change your password.",
            Self::Yourself => "You cannot remove yourself.",
            Self::Gone => "This user is no longer on the list.",
            Self::Changing => "Wait for the printer to answer.",
            Self::NameMissing => SigningIn::USERNAME_MISSING,
            Self::OldMissing => "Type your current password.",
            Self::PasswordMissing => "Type the new password.",
            Self::RepeatMissing => "Type the new password again.",
            Self::Different => "The new passwords do not match.",
        }
    }
}

impl fmt::Display for UserReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.words())
    }
}

impl UserForm {
    pub const OLD: &str = "Current password";
    pub const NEW: &str = "New password";
    pub const AGAIN: &str = "Repeat new password";
    pub const STAYS: &str = "You stay signed in here and on your other devices.";
    pub const BACK: &str = "Cancel";

    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "Add user",
            Self::Password => "Change password",
        }
    }

    pub fn first(self) -> &'static str {
        match self {
            Self::Add => SigningIn::USERNAME,
            Self::Password => Self::OLD,
        }
    }

    pub fn enter(self, first: &str, new: &str, again: &str) -> Result<Action, UserReason> {
        match self {
            Self::Add if first.trim().is_empty() => return Err(UserReason::NameMissing),
            Self::Password if first.is_empty() => return Err(UserReason::OldMissing),
            _ => {}
        }

        if new.is_empty() {
            return Err(UserReason::PasswordMissing);
        }

        if again.is_empty() {
            return Err(UserReason::RepeatMissing);
        }

        if new != again {
            return Err(UserReason::Different);
        }

        let password = Secret::new(new);
        let work = match self {
            Self::Add => Work::Add {
                name: first.trim().to_owned(),
                password,
            },
            Self::Password => Work::Password {
                old: Secret::new(first),
                new: password,
            },
        };

        Ok(UserDeed(work).into())
    }
}

impl UsersCard {
    pub const TITLE: &str = "Users and API key";
    pub const EMPTY: &str = "Nobody has a user name yet.";
    pub const SHOW: &str = "Show API key";
    pub const HIDE: &str = "Hide API key";
    pub const COPY: &str = "Copy API key";
    pub const COPIED: &str = "Copied";
    pub const COPY_FAILED: &str = "Select the key and copy it by hand.";
    pub const RENEW: &str = "Renew API key";
    pub const REMOVE: &str = "Remove";
    pub const READ: &str = "Read users";
    pub const NOT_READ: &str = "The users of this printer are not read yet.";
    pub(crate) const PASSWORD_CHANGED: &str = "Password changed";
    pub(crate) const API_KEY_RENEWED: &str = "API key renewed";
    pub(crate) const API_KEY_RENEWED_WORDS: &str =
        "Show the new key to copy it for your other programs.";
    pub(crate) const API_KEY_MAY_HAVE_CHANGED: &str = "The API key may have changed";
    pub(crate) const API_KEY_MAY_HAVE_CHANGED_WORDS: &str = "If the old key no longer works, sign in as a user or get the new key from a device that is still connected.";

    pub fn available(session: &Session) -> bool {
        session.has_component("authorization")
            && server_listens(session.phase()).is_ok()
            && !session.accounts.unavailable
    }

    pub fn of(session: &Session, seconds_east: impl Fn(Duration) -> i32) -> Option<Self> {
        let accounts = &session.accounts;

        accounts.who.as_ref()?;

        let list = accounts.list.kept()?;

        if !Self::available(session) {
            return None;
        }

        let rows = list
            .users
            .iter()
            .map(|user| {
                let name = user.username.clone();
                let title = if accounts.is_me(&name) {
                    format!("{name} (you)")
                } else {
                    name.clone()
                };
                let created = user
                    .created_on
                    .and_then(|time| Duration::try_from_secs_f64(time).ok())
                    .map(|when| format!("Added {}", date_and_time(when, &seconds_east)));
                let refusal = session
                    .offer(&Self::remove(&name))
                    .reason()
                    .map(ToString::to_string);

                UserRow {
                    name,
                    title,
                    created,
                    refusal,
                }
            })
            .collect();

        Some(Self {
            rows,
            password: accounts.password(),
            problem: accounts.list.problem().map(str::to_owned),
            changing: accounts.changing,
            key_revision: accounts.key_revision,
        })
    }

    pub fn read() -> Action {
        UserDeed(Work::Read).into()
    }

    pub fn renew() -> Action {
        UserDeed(Work::Renew).into()
    }

    pub fn remove(name: &str) -> Action {
        UserDeed(Work::Remove(name.to_owned())).into()
    }
}

impl Accounts {
    fn is_me(&self, name: &str) -> bool {
        self.who
            .as_ref()
            .is_some_and(|who| who.username == name && who.source != "cloudflare")
    }

    fn password(&self) -> Result<(), &'static str> {
        let Some(who) = &self.who else {
            return Err(UserReason::NotSignedIn.words());
        };

        match (who.source.as_str(), who.username.as_str()) {
            ("cloudflare", _) => {
                Err("Cloudflare let you in, so there is no password to change here.")
            }

            (_, "_API_KEY_USER_") => {
                Err("You came in with the API key, so there is no password to change here.")
            }

            (_, "_TRUSTED_USER_") => {
                Err("The printer trusts this network, so there is no password to change here.")
            }

            ("moonraker", _)
                if self.list.kept().is_some_and(|list| {
                    list.users.iter().any(|user| user.username == who.username)
                }) =>
            {
                Ok(())
            }

            _ => Err(UserReason::NotSignedIn.words()),
        }
    }
}

impl UserDeed {
    pub fn label(&self) -> &'static str {
        match self.0 {
            Work::Read => UsersCard::READ,
            Work::Add { .. } => UserForm::Add.label(),
            Work::Password { .. } => UserForm::Password.label(),
            Work::Remove(_) => UsersCard::REMOVE,
            Work::Show(_) => UsersCard::SHOW,
            Work::Renew => UsersCard::RENEW,
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match self.check(session) {
            Err(why) => Offer::Refused(why),
            Ok(Some(question)) => Offer::Ask(question),
            Ok(None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        let question = self.check(session)?;

        Ok(Effect {
            title: question
                .as_ref()
                .map_or_else(|| format!("{}?", self.label()), |q| q.title.clone()),
            words: question.map_or_default(|q| q.consequence),
            script: None,
        })
    }

    fn check(&self, session: &Session) -> Result<Option<Question>, Reason> {
        server_listens(session.phase())?;

        if !UsersCard::available(session) {
            return Err(Reason::Users(UserReason::NotServed));
        }

        let accounts = &session.accounts;

        if matches!(self.0, Work::Read) {
            return Ok(None);
        }

        if accounts.changing {
            return Err(Reason::Users(UserReason::Changing));
        }

        let Some(list) = accounts
            .list
            .kept()
            .filter(|_| accounts.who.is_some() && accounts.list.problem().is_none())
        else {
            return Err(Reason::StillReading);
        };

        let (title, consequence) = match &self.0 {
            Work::Password { .. } if accounts.password().is_err() => {
                return Err(Reason::Users(UserReason::NotSignedIn));
            }

            Work::Remove(name) => {
                if accounts.is_me(name) {
                    return Err(Reason::Users(UserReason::Yourself));
                }

                if !list.users.iter().any(|user| user.username == *name) {
                    return Err(Reason::Users(UserReason::Gone));
                }

                let mut words = format!("This ends all sessions for {name}.");

                if list.users.len() == 1 {
                    words.push_str(" This is the last user. Even if logins are forced, trusted devices can then come in without signing in.");
                }
                (format!("Remove {name}?"), words)
            }

            Work::Renew => {
                let mut words = "Every program using the old key, including any slicer that uses it, will need the new one to connect again.".to_owned();

                if matches!(session.credential(), Some(Credential::ApiKey(_))) {
                    words.push_str(" This app uses it too and will take the new key. If the answer is lost, you may have to sign in again.");
                }
                ("Renew the API key?".to_owned(), words)
            }

            _ => return Ok(None),
        };

        Ok(Some(Question {
            title,
            consequence,
            yes: match self.0 {
                Work::Renew => "Renew",
                _ => self.label(),
            }
            .to_owned(),
            no: "Leave it".to_owned(),
            is_provisional: false,
        }))
    }
}

impl From<UserDeed> for Action {
    fn from(deed: UserDeed) -> Self {
        Self::Users(deed)
    }
}
