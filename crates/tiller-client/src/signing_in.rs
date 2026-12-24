pub struct SigningIn;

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

    pub const API_KEY: &str = "API key";
    pub const API_KEY_HELP: &str = "The one Moonraker made for itself. On the printer's computer, \
                                    moonraker/scripts/fetch-apikey.sh shows it.";
    pub const API_KEY_MISSING: &str = "Type the API key first.";

    pub const USER: &str = "User";
    pub const USERNAME: &str = "User name";
    pub const USERNAME_MISSING: &str = "Type the user's name first.";
    pub const PASSWORD: &str = "Password";
    pub const PASSWORD_HELP: &str = "Used once and not kept. What is kept is the pass the printer \
                                     gives for it.";
    pub const PASSWORD_MISSING: &str = "Type the password first.";

    pub const UNPROTECTED: &str = "The way to this address is not encrypted. What you type travels \
                                   unprotected, and others on the same network could read it.";

    pub const KEY_IS_FORGOTTEN: &str =
        "tiller forgets the API key. The printer goes on accepting it.";

    pub fn ends_everywhere(username: &str) -> String {
        format!("{username} is signed out of this printer on every device.")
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
