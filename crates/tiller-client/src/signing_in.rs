use crate::Credential;

pub struct SigningIn;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SigningWay {
    #[default]
    ApiKey,
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfilled {
    ApiKey,
    Username,
    Password,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    ApiKey,
    Password { words: String },
    SignIn,
}

const KEY_NOT_ACCEPTED: &str = "The printer does not accept this API key. It was mistyped, or a \
                                new one has been made since.";
const PASSWORD_NOT_ACCEPTED: &str = "The printer did not accept the name and the password.";
const SIGN_IN_ENDED: &str = "The sign-in has ended: it ran out, or the user was signed out \
                             elsewhere. Sign in again.";

impl SigningIn {
    pub const HEADLINE: &str = "The printer asks for a key";
    pub const WANTED: &str = "It lets in only who shows its API key or signs in as a user.";
    pub const WANTED_ALL_OF_A_SUDDEN: &str = "It lets in only who shows its API key or signs in as a user. Until now it let tiller in \
         without. Unless somebody changed that, another device may have the printer's address: \
         look before you type a key.";

    pub const SIGN_IN: &str = "Sign in";
    pub const SIGN_OUT: &str = "Sign out";
    pub const SIGNING_IN: &str = "Signing in";
    pub const STAY_SIGNED_IN: &str = "Stay signed in";
    pub const KEEP_ON_THIS_DEVICE: &str = "Keep me signed in on this device";
    pub const NOT_KEPT: &str = "Off, it lasts until this tab is closed.";
    pub const NOT_CONNECTED: &str = "There is no connection to the printer.";
    pub const THE_CARD: &str = "Who is signed in";
    pub const WITH_THE_API_KEY: &str = "This device shows the printer's API key.";

    pub const API_KEY: &str = "API key";
    pub const API_KEY_HELP: &str = "The one Moonraker made for itself. On the printer's computer, \
                                    moonraker/scripts/fetch-apikey.sh shows it.";
    pub const API_KEY_MISSING: &str = "Type the API key first.";

    pub const USER: &str = "User";
    pub const USERNAME: &str = "User name";
    pub const USERNAME_MISSING: &str = "Type the user's name first.";
    pub const PASSWORD: &str = "Password";
    pub const WAY: &str = "Sign in with";
    pub const SOURCE: &str = "Source";
    pub const KEPT_UNREADABLE: &str = "The kept sign-in could not be read. Sign in again.";
    pub const NOT_KEPT_HERE: &str = "The sign-in could not be kept on this device.";
    pub const PASSWORD_HELP: &str = "Used once and not kept. What is kept is the pass the printer \
                                     gives for it.";
    pub const PASSWORD_MISSING: &str = "Type the password first.";

    pub const UNPROTECTED: &str = "The way to this address is not encrypted. What you type travels \
                                   unprotected, and others on the same network could read it.";

    pub const KEY_IS_FORGOTTEN: &str =
        "tiller forgets the API key. The printer goes on accepting it.";

    pub fn to(printer: &str) -> String {
        format!("{} to {printer}", Self::SIGN_IN)
    }

    pub fn out_of(printer: &str) -> String {
        format!("{} of {printer}?", Self::SIGN_OUT)
    }

    pub fn as_user(username: &str) -> String {
        format!("Signed in as {username}.")
    }

    pub fn what_signing_out_does(username: Option<&str>) -> String {
        username.map_or_else(|| Self::KEY_IS_FORGOTTEN.to_owned(), Self::ends_everywhere)
    }

    pub fn ends_everywhere(username: &str) -> String {
        format!("{username} is signed out of this printer on every device.")
    }
}

impl SigningWay {
    pub fn label(self) -> &'static str {
        match self {
            Self::ApiKey => SigningIn::API_KEY,
            Self::User => SigningIn::USER,
        }
    }

    pub fn credential(
        self,
        api_key: &str,
        username: &str,
        password: &str,
    ) -> Result<Credential, Unfilled> {
        match self {
            Self::ApiKey => match api_key.trim() {
                "" => Err(Unfilled::ApiKey),
                key => Ok(Credential::ApiKey(key.to_owned())),
            },

            Self::User => match (username.trim(), password) {
                ("", _) => Err(Unfilled::Username),
                (_, "") => Err(Unfilled::Password),
                (username, password) => Ok(Credential::Password {
                    username: username.to_owned(),
                    password: password.to_owned(),
                }),
            },
        }
    }
}

impl Unfilled {
    pub fn words(self) -> &'static str {
        match self {
            Self::ApiKey => SigningIn::API_KEY_MISSING,
            Self::Username => SigningIn::USERNAME_MISSING,
            Self::Password => SigningIn::PASSWORD_MISSING,
        }
    }
}

impl Rejection {
    pub fn advice(&self) -> &'static str {
        match self {
            Self::ApiKey => KEY_NOT_ACCEPTED,
            Self::Password { .. } => PASSWORD_NOT_ACCEPTED,
            Self::SignIn => SIGN_IN_ENDED,
        }
    }

    pub fn sentence(&self) -> String {
        match self {
            Self::Password { words } if !words.trim().is_empty() => {
                format!("The printer did not let you in: {}", words.trim())
            }

            Self::ApiKey | Self::Password { .. } | Self::SignIn => self.advice().to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_becomes_a_credential_or_says_which_field_is_empty() {
        let user = |name, password| SigningWay::User.credential("", name, password);

        assert_eq!(
            SigningWay::ApiKey.credential("  key \n", "", ""),
            Ok(Credential::ApiKey("key".to_owned()))
        );
        assert_eq!(
            SigningWay::ApiKey.credential("  ", "anna", "x"),
            Err(Unfilled::ApiKey)
        );
        assert_eq!(user(" ", "x"), Err(Unfilled::Username));
        assert_eq!(user("anna", ""), Err(Unfilled::Password));
        assert_eq!(
            user(" anna ", " pass "),
            Ok(Credential::Password {
                username: "anna".to_owned(),
                password: " pass ".to_owned()
            })
        );
    }
}
