use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq)]
pub enum Credential {
    AccessToken(String),
    ApiKey(String),
    Password { username: String, password: String },
    RefreshToken { username: String, token: String },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kept {
    ApiKey(String),
    User {
        username: String,
        refresh_token: String,
    },
}

impl Credential {
    pub fn username(&self) -> Option<&str> {
        match self {
            Self::Password { username, .. } | Self::RefreshToken { username, .. } => Some(username),
            Self::AccessToken(_) | Self::ApiKey(_) => None,
        }
    }

    pub fn to_be_kept(&self) -> Option<String> {
        let kept = match self.clone() {
            Self::ApiKey(key) => Kept::ApiKey(key),

            Self::RefreshToken { username, token } => Kept::User {
                username,
                refresh_token: token,
            },

            Self::AccessToken(_) | Self::Password { .. } => return None,
        };

        serde_json::to_string(&kept).ok()
    }

    pub fn from_what_was_kept(text: &str) -> Option<Self> {
        let kept = serde_json::from_str(text).ok()?;

        Some(match kept {
            Kept::ApiKey(key) => Self::ApiKey(key),

            Kept::User {
                username,
                refresh_token,
            } => Self::RefreshToken {
                username,
                token: refresh_token,
            },
        })
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AccessToken(_) => "AccessToken(..)",
            Self::ApiKey(_) => "ApiKey(..)",
            Self::Password { .. } => "Password(..)",
            Self::RefreshToken { .. } => "RefreshToken(..)",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> [Credential; 4] {
        let (username, secret) = ("anna".to_owned(), "hunter2".to_owned());

        [
            Credential::AccessToken(secret.clone()),
            Credential::ApiKey(secret.clone()),
            Credential::Password {
                username: username.clone(),
                password: secret.clone(),
            },
            Credential::RefreshToken {
                username,
                token: secret,
            },
        ]
    }

    #[test]
    fn only_a_key_and_a_refresh_token_are_kept_and_they_come_back_whole() {
        let kept = all().map(|credential| {
            let text = credential.to_be_kept();

            text.map(|text| Credential::from_what_was_kept(&text) == Some(credential))
        });

        assert_eq!(kept, [None, Some(true), None, Some(true)]);
        assert_eq!(Credential::from_what_was_kept("hunter2"), None);
    }

    #[test]
    fn what_is_shown_to_developers_carries_no_secret() {
        for credential in all() {
            assert!(!format!("{credential:?}").contains("hunter2"));
        }
    }
}
